//! Message Service
//!
//! Provides business logic for message management operations.

use crate::attachments::{AttachmentRef, PendingAttachment};
use crate::db::{
    models::Message,
    repository::{AttachmentRepository, MessageRepository},
};
use crate::services::ServiceContext;
use anyhow::{Context, Result};
use chrono::Utc;
use std::collections::HashMap;
use uuid::Uuid;

/// Service for managing messages
#[derive(Clone)]
pub struct MessageService {
    context: ServiceContext,
}

impl MessageService {
    /// Create a new message service
    pub fn new(context: ServiceContext) -> Self {
        Self { context }
    }

    /// The images sent in a session, by message. A stored file that is gone
    /// marks its reference `missing`.
    pub async fn images_for_session(
        &self,
        session_id: Uuid,
    ) -> Result<HashMap<Uuid, Vec<AttachmentRef>>> {
        let rows = AttachmentRepository::new(self.context.pool())
            .images_of_session(session_id)
            .await?;
        let mut images: HashMap<Uuid, Vec<AttachmentRef>> = HashMap::new();
        for row in &rows {
            if let Some(mut image) = AttachmentRef::from_row(row, session_id) {
                image.missing = self
                    .context
                    .attachments
                    .as_ref()
                    .and_then(|store| store.size_of(session_id, &image))
                    .is_none();
                images.entry(row.message_id).or_default().push(image);
            }
        }
        Ok(images)
    }

    /// The highest attachment number used in a session, 0 for none.
    pub async fn highest_attachment_number(&self, session_id: Uuid) -> Result<u32> {
        AttachmentRepository::new(self.context.pool())
            .highest_number(session_id)
            .await
    }

    /// Create a new message
    pub async fn create_message(
        &self,
        session_id: Uuid,
        role: String,
        content: String,
    ) -> Result<Message> {
        self.create_message_with_attachments(session_id, role, content, &[], None)
            .await
    }

    /// Create a message and the rows of its attachments, all or none.
    /// `chat_mode` is the mode it ran in.
    pub async fn create_message_with_attachments(
        &self,
        session_id: Uuid,
        role: String,
        content: String,
        attachments: &[PendingAttachment],
        chat_mode: Option<&str>,
    ) -> Result<Message> {
        let repo = MessageRepository::new(self.context.pool());

        // `sequence` is a placeholder: MessageRepository::create computes the
        // real value atomically (MAX(sequence)+1 in the same INSERT
        // statement) and writes it back, so two concurrent calls for the
        // same session can never be assigned the same sequence number.
        let mut message = Message {
            id: Uuid::new_v4(),
            session_id,
            role,
            content,
            sequence: 0,
            created_at: Utc::now(),
            token_count: None,
            cost: None,
            provider_name: None,
            perf_metrics_json: None,
            tool_log: None,
            incomplete: false,
            chat_mode: chat_mode.map(str::to_string),
        };

        let rows: Vec<_> = attachments.iter().map(|a| a.row(message.id)).collect();
        repo.create_with_attachments(&mut message, &rows)
            .await
            .context("Failed to create message")?;

        tracing::debug!(
            "Created new message: {} in session {} (seq: {})",
            message.id,
            session_id,
            message.sequence
        );
        Ok(message)
    }

    /// Get a message by ID
    pub async fn get_message(&self, id: Uuid) -> Result<Option<Message>> {
        let repo = MessageRepository::new(self.context.pool());
        repo.find_by_id(id).await.context("Failed to get message")
    }

    /// Get a message by ID, returning an error if not found
    pub async fn get_message_required(&self, id: Uuid) -> Result<Message> {
        self.get_message(id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Message not found: {}", id))
    }

    /// List all messages for a session
    pub async fn list_messages_for_session(&self, session_id: Uuid) -> Result<Vec<Message>> {
        let repo = MessageRepository::new(self.context.pool());
        repo.find_by_session(session_id)
            .await
            .context("Failed to list messages for session")
    }

    /// Update message usage statistics
    pub async fn update_message_usage(&self, id: Uuid, token_count: i32, cost: f64) -> Result<()> {
        let mut message = self.get_message_required(id).await?;
        message.token_count = Some(token_count);
        message.cost = Some(cost);

        let repo = MessageRepository::new(self.context.pool());
        repo.update(&message)
            .await
            .context("Failed to update message usage")?;

        tracing::debug!(
            "Updated message usage: {} ({} tokens, ${:.4})",
            id,
            token_count,
            cost
        );
        Ok(())
    }

    /// Record the summary of the tool calls that produced this message.
    /// Store the partial text of an interrupted assistant reply, marked
    /// incomplete: kept for the user, left out of rebuilt context.
    pub async fn create_incomplete_message(
        &self,
        session_id: Uuid,
        partial_text: String,
        chat_mode: Option<&str>,
    ) -> Result<Message> {
        let repo = MessageRepository::new(self.context.pool());
        let mut message = Message::new(session_id, "assistant".to_string(), partial_text, 0);
        message.incomplete = true;
        message.chat_mode = chat_mode.map(str::to_string);
        repo.create(&mut message)
            .await
            .context("Failed to create incomplete message")?;
        Ok(message)
    }

    pub async fn update_message_tool_log(&self, id: Uuid, tool_log: &str) -> Result<()> {
        let mut message = self.get_message_required(id).await?;
        message.tool_log = Some(tool_log.to_string());

        let repo = MessageRepository::new(self.context.pool());
        repo.update(&message)
            .await
            .context("Failed to update message tool log")?;

        tracing::debug!("Updated message tool log: {}", id);
        Ok(())
    }

    /// Record which provider generated this message and, if available, its
    /// runtime performance metrics (load/prefill/generation durations).
    /// `perf_metrics` is only populated for providers that expose this level
    /// of detail (currently the native Ollama provider).
    pub async fn update_message_metrics(
        &self,
        id: Uuid,
        provider_name: &str,
        perf_metrics: Option<&crate::llm::provider::PerfMetrics>,
    ) -> Result<()> {
        let mut message = self.get_message_required(id).await?;
        message.provider_name = Some(provider_name.to_string());
        message.perf_metrics_json = perf_metrics
            .map(serde_json::to_string)
            .transpose()
            .context("Failed to serialize perf_metrics")?;

        let repo = MessageRepository::new(self.context.pool());
        repo.update(&message)
            .await
            .context("Failed to update message metrics")?;

        tracing::debug!(
            "Updated message metrics: {} (provider: {})",
            id,
            provider_name
        );
        Ok(())
    }

    /// Delete a message
    pub async fn delete_message(&self, id: Uuid) -> Result<()> {
        let repo = MessageRepository::new(self.context.pool());
        let files = repo.delete(id).await.context("Failed to delete message")?;
        self.context.delete_attachment_files(files);

        tracing::debug!("Deleted message: {}", id);
        Ok(())
    }

    /// Delete all messages for a session
    pub async fn delete_messages_for_session(&self, session_id: Uuid) -> Result<()> {
        let repo = MessageRepository::new(self.context.pool());
        let files = repo
            .delete_by_session(session_id)
            .await
            .context("Failed to delete messages for session")?;
        self.context.delete_attachment_files(files);

        tracing::info!("Deleted messages for session {}", session_id);
        Ok(())
    }

    /// Count messages in a session
    pub async fn count_messages_in_session(&self, session_id: Uuid) -> Result<i64> {
        let repo = MessageRepository::new(self.context.pool());
        repo.count_by_session(session_id)
            .await
            .context("Failed to count messages in session")
    }

    /// Get the last message in a session
    pub async fn get_last_message(&self, session_id: Uuid) -> Result<Option<Message>> {
        let messages = self.list_messages_for_session(session_id).await?;
        Ok(messages.into_iter().last())
    }

    /// Get messages by role
    pub async fn get_messages_by_role(&self, session_id: Uuid, role: &str) -> Result<Vec<Message>> {
        let messages = self.list_messages_for_session(session_id).await?;
        Ok(messages.into_iter().filter(|m| m.role == role).collect())
    }

    /// Calculate total tokens for a session
    pub async fn calculate_total_tokens(&self, session_id: Uuid) -> Result<i32> {
        let messages = self.list_messages_for_session(session_id).await?;
        let total = messages.iter().filter_map(|m| m.token_count).sum();
        Ok(total)
    }

    /// Calculate total cost for a session
    pub async fn calculate_total_cost(&self, session_id: Uuid) -> Result<f64> {
        let messages = self.list_messages_for_session(session_id).await?;
        let total = messages.iter().filter_map(|m| m.cost).sum();
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::SessionService;

    async fn create_test_service() -> (MessageService, SessionService) {
        use crate::db::Database;

        let db = Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        let pool = db.pool().clone();

        let context = ServiceContext::new(pool);
        (
            MessageService::new(context.clone()),
            SessionService::new(context),
        )
    }

    /// Regression: the non-interactive `run` path created an assistant
    /// message and then immediately called `update_message_usage` on it,
    /// which failed with "Message not found". This never reproduced in the
    /// other tests because they use `connect_in_memory` - a single shared
    /// connection with no WAL. The real app uses a *file-backed* pool with
    /// `max_connections(5)` and WAL, where the INSERT and the follow-up
    /// SELECT can land on different pooled connections; a write that isn't
    /// durably committed before the read is issued is invisible to the other
    /// connection. This test exercises that exact create-then-read across a
    /// real file-backed WAL pool so the bug can't come back unnoticed.
    #[tokio::test]
    async fn create_then_update_survives_a_file_backed_wal_pool() {
        use crate::db::Database;

        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("crustly.db");
        let db = Database::connect(&db_path).await.unwrap();
        db.run_migrations().await.unwrap();

        let context = ServiceContext::new(db.pool().clone());
        let message_service = MessageService::new(context.clone());
        let session_service = SessionService::new(context);

        let session = session_service
            .create_session(Some("run".to_string()))
            .await
            .unwrap();

        // Do this a handful of times: a connection-visibility race is
        // timing-dependent, so a single pass could get lucky.
        for _ in 0..10 {
            let message = message_service
                .create_message(session.id, "assistant".to_string(), "hi".to_string())
                .await
                .unwrap();

            message_service
                .update_message_usage(message.id, 42, 0.01)
                .await
                .expect("a just-created message must be found by the very next update");
        }
    }

    #[tokio::test]
    async fn test_create_message() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        let message = message_service
            .create_message(session.id, "user".to_string(), "Hello".to_string())
            .await
            .unwrap();

        assert_eq!(message.session_id, session.id);
        assert_eq!(message.role, "user");
        assert_eq!(message.content, "Hello");
        assert_eq!(message.sequence, 1);
    }

    #[tokio::test]
    async fn test_get_message() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        let created = message_service
            .create_message(session.id, "user".to_string(), "Test".to_string())
            .await
            .unwrap();

        let found = message_service.get_message(created.id).await.unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().id, created.id);
    }

    #[tokio::test]
    async fn test_list_messages_for_session() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        message_service
            .create_message(session.id, "user".to_string(), "Message 1".to_string())
            .await
            .unwrap();
        message_service
            .create_message(session.id, "assistant".to_string(), "Message 2".to_string())
            .await
            .unwrap();

        let messages = message_service
            .list_messages_for_session(session.id)
            .await
            .unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].sequence, 1);
        assert_eq!(messages[1].sequence, 2);
    }

    #[tokio::test]
    async fn test_update_message_usage() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        let message = message_service
            .create_message(session.id, "user".to_string(), "Test".to_string())
            .await
            .unwrap();

        message_service
            .update_message_usage(message.id, 100, 0.05)
            .await
            .unwrap();

        let updated = message_service
            .get_message_required(message.id)
            .await
            .unwrap();
        assert_eq!(updated.token_count, Some(100));
        assert_eq!(updated.cost, Some(0.05));
    }

    #[tokio::test]
    async fn test_update_message_metrics_with_perf_data() {
        use crate::llm::provider::PerfMetrics;

        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();
        let message = message_service
            .create_message(session.id, "assistant".to_string(), "Hi".to_string())
            .await
            .unwrap();

        let perf = PerfMetrics {
            load_duration_ms: Some(0),
            prompt_eval_duration_ms: Some(50),
            eval_duration_ms: Some(400),
            total_duration_ms: Some(450),
            model_was_loaded: Some(true),
            ..Default::default()
        };
        message_service
            .update_message_metrics(message.id, "ollama", Some(&perf))
            .await
            .unwrap();

        let updated = message_service
            .get_message_required(message.id)
            .await
            .unwrap();
        assert_eq!(updated.provider_name, Some("ollama".to_string()));
        let stored: PerfMetrics =
            serde_json::from_str(&updated.perf_metrics_json.unwrap()).unwrap();
        assert_eq!(stored.eval_duration_ms, Some(400));
    }

    #[tokio::test]
    async fn test_update_message_metrics_without_perf_data() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();
        let message = message_service
            .create_message(session.id, "assistant".to_string(), "Hi".to_string())
            .await
            .unwrap();

        message_service
            .update_message_metrics(message.id, "anthropic", None)
            .await
            .unwrap();

        let updated = message_service
            .get_message_required(message.id)
            .await
            .unwrap();
        assert_eq!(updated.provider_name, Some("anthropic".to_string()));
        assert_eq!(updated.perf_metrics_json, None);
    }

    #[tokio::test]
    async fn test_delete_message() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        let message = message_service
            .create_message(session.id, "user".to_string(), "Test".to_string())
            .await
            .unwrap();

        message_service.delete_message(message.id).await.unwrap();

        let result = message_service.get_message(message.id).await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_delete_messages_for_session() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        message_service
            .create_message(session.id, "user".to_string(), "Message 1".to_string())
            .await
            .unwrap();
        message_service
            .create_message(session.id, "assistant".to_string(), "Message 2".to_string())
            .await
            .unwrap();

        message_service
            .delete_messages_for_session(session.id)
            .await
            .unwrap();

        let messages = message_service
            .list_messages_for_session(session.id)
            .await
            .unwrap();
        assert_eq!(messages.len(), 0);
    }

    #[tokio::test]
    async fn test_count_messages_in_session() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        message_service
            .create_message(session.id, "user".to_string(), "Message 1".to_string())
            .await
            .unwrap();
        message_service
            .create_message(session.id, "assistant".to_string(), "Message 2".to_string())
            .await
            .unwrap();

        let count = message_service
            .count_messages_in_session(session.id)
            .await
            .unwrap();
        assert_eq!(count, 2);
    }

    #[tokio::test]
    async fn test_get_last_message() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        message_service
            .create_message(session.id, "user".to_string(), "First".to_string())
            .await
            .unwrap();
        let last = message_service
            .create_message(session.id, "assistant".to_string(), "Last".to_string())
            .await
            .unwrap();

        let result = message_service.get_last_message(session.id).await.unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap().id, last.id);
    }

    #[tokio::test]
    async fn test_get_messages_by_role() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        message_service
            .create_message(session.id, "user".to_string(), "User 1".to_string())
            .await
            .unwrap();
        message_service
            .create_message(
                session.id,
                "assistant".to_string(),
                "Assistant 1".to_string(),
            )
            .await
            .unwrap();
        message_service
            .create_message(session.id, "user".to_string(), "User 2".to_string())
            .await
            .unwrap();

        let user_messages = message_service
            .get_messages_by_role(session.id, "user")
            .await
            .unwrap();
        assert_eq!(user_messages.len(), 2);

        let assistant_messages = message_service
            .get_messages_by_role(session.id, "assistant")
            .await
            .unwrap();
        assert_eq!(assistant_messages.len(), 1);
    }

    #[tokio::test]
    async fn test_calculate_totals() {
        let (message_service, session_service) = create_test_service().await;
        let session = session_service
            .create_session(Some("Test".to_string()))
            .await
            .unwrap();

        let msg1 = message_service
            .create_message(session.id, "user".to_string(), "Message 1".to_string())
            .await
            .unwrap();
        message_service
            .update_message_usage(msg1.id, 100, 0.05)
            .await
            .unwrap();

        let msg2 = message_service
            .create_message(session.id, "assistant".to_string(), "Message 2".to_string())
            .await
            .unwrap();
        message_service
            .update_message_usage(msg2.id, 200, 0.10)
            .await
            .unwrap();

        let total_tokens = message_service
            .calculate_total_tokens(session.id)
            .await
            .unwrap();
        let total_cost = message_service
            .calculate_total_cost(session.id)
            .await
            .unwrap();

        assert_eq!(total_tokens, 300);
        assert!((total_cost - 0.15).abs() < 0.0001);
    }
}
