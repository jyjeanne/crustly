//! Message Repository
//!
//! Database operations for messages.

use super::attachment::{AttachmentRepository, Doomed};
use crate::db::models::{Attachment, Message};
use anyhow::{Context, Result};
use sqlx::SqlitePool;
use uuid::Uuid;

/// Repository for message operations
#[derive(Clone)]
pub struct MessageRepository {
    pool: SqlitePool,
}

impl MessageRepository {
    /// Create a new message repository
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Find message by ID
    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<Message>> {
        let message = sqlx::query_as::<_, Message>("SELECT * FROM messages WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .context("Failed to find message")?;

        Ok(message)
    }

    /// Find all messages for a session
    pub async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<Message>> {
        let messages = sqlx::query_as::<_, Message>(
            "SELECT * FROM messages WHERE session_id = ? ORDER BY sequence ASC",
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await
        .context("Failed to find messages by session")?;

        Ok(messages)
    }

    /// Create a new message.
    ///
    /// `message.sequence` is computed here, not trusted from the caller: the
    /// service layer used to read `COUNT(*)` and add 1 in a separate
    /// round-trip before this INSERT, which is a classic read-then-write
    /// race - two concurrent `create_message` calls for the same session
    /// (e.g. overlapping tool-result persistence) could read the same count
    /// and insert duplicate sequence numbers with no error, silently
    /// corrupting message ordering. Computing `MAX(sequence) + 1` inside the
    /// same INSERT statement makes the read and write atomic: SQLite holds
    /// the writer lock for the whole statement, so no other connection can
    /// interleave between the subquery and the insert. `message.sequence` is
    /// overwritten with the value SQLite actually assigned.
    pub async fn create(&self, message: &mut Message) -> Result<()> {
        self.create_with_attachments(message, &[]).await
    }

    /// [`Self::create`], with the rows of the message's attachments in the
    /// same transaction: either all of them exist, or none.
    pub async fn create_with_attachments(
        &self,
        message: &mut Message,
        attachments: &[Attachment],
    ) -> Result<()> {
        // Both statements run on ONE explicitly-acquired connection, inside an
        // explicit transaction, for two reasons:
        //
        // 1. Atomic sequence assignment. `sequence` is computed as
        //    `MAX(sequence)+1` for the session; the INSERT and the read-back
        //    must not have another writer interleave between them, or two
        //    concurrent creates could be assigned the same sequence.
        //
        // 2. Durable visibility across the pool. This used to be a single
        //    `INSERT ... RETURNING sequence` run through
        //    `query_scalar().fetch_one()`. sqlx-sqlite classifies any
        //    statement that returns rows as a read-query and does NOT
        //    auto-commit it, so on a file-backed WAL pool the row stayed in the
        //    connection's pending transaction and was invisible to every other
        //    pooled connection. The immediate follow-up
        //    `update_message_usage` (which acquires a *different* connection)
        //    then failed with "Message not found". Committing an explicit
        //    transaction here makes the write durable before this returns.
        let mut tx = self.pool.begin().await.context("Failed to begin tx")?;

        sqlx::query(
            r#"
            INSERT INTO messages (id, session_id, role, content, sequence,
                                 created_at, token_count, cost, provider_name, perf_metrics_json,
                                 tool_log, incomplete, chat_mode)
            VALUES (?, ?, ?, ?,
                    (SELECT COALESCE(MAX(sequence), 0) + 1 FROM messages WHERE session_id = ?),
                    ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(message.id.to_string())
        .bind(message.session_id.to_string())
        .bind(&message.role)
        .bind(&message.content)
        .bind(message.session_id.to_string())
        .bind(message.created_at.timestamp())
        .bind(message.token_count)
        .bind(message.cost)
        .bind(&message.provider_name)
        .bind(&message.perf_metrics_json)
        .bind(&message.tool_log)
        .bind(i64::from(message.incomplete))
        .bind(&message.chat_mode)
        .execute(&mut *tx)
        .await
        .context("Failed to create message")?;

        // Read back the sequence SQLite actually assigned, on the same
        // connection and before commit, so it reflects this INSERT.
        let sequence: i32 = sqlx::query_scalar("SELECT sequence FROM messages WHERE id = ?")
            .bind(message.id.to_string())
            .fetch_one(&mut *tx)
            .await
            .context("Failed to read back message sequence")?;

        for attachment in attachments {
            AttachmentRepository::insert(&mut tx, attachment).await?;
        }

        tx.commit().await.context("Failed to commit message")?;

        message.sequence = sequence;

        tracing::debug!(
            "Created message: {} in session: {} (seq: {})",
            message.id,
            message.session_id,
            sequence
        );
        Ok(())
    }

    /// Update an existing message
    pub async fn update(&self, message: &Message) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE messages
            SET content = ?, token_count = ?, cost = ?, provider_name = ?, perf_metrics_json = ?,
                tool_log = ?
            WHERE id = ?
            "#,
        )
        .bind(&message.content)
        .bind(message.token_count)
        .bind(message.cost)
        .bind(&message.provider_name)
        .bind(&message.perf_metrics_json)
        .bind(&message.tool_log)
        .bind(message.id.to_string())
        .execute(&self.pool)
        .await
        .context("Failed to update message")?;

        tracing::debug!("Updated message: {}", message.id);
        Ok(())
    }

    /// Delete a message. Returns the paths of its attachments, whose files
    /// the caller deletes.
    pub async fn delete(&self, id: Uuid) -> Result<Vec<String>> {
        let paths = AttachmentRepository::new(self.pool.clone())
            .delete_owners(Doomed::Message(id))
            .await
            .context("Failed to delete message")?;

        tracing::debug!("Deleted message: {}", id);
        Ok(paths)
    }

    /// List all messages for a session
    pub async fn list_by_session(&self, session_id: Uuid) -> Result<Vec<Message>> {
        self.find_by_session(session_id).await
    }

    /// Count messages in a session
    pub async fn count_by_session(&self, session_id: Uuid) -> Result<i64> {
        let result: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM messages WHERE session_id = ?")
            .bind(session_id.to_string())
            .fetch_one(&self.pool)
            .await
            .context("Failed to count messages")?;

        Ok(result.0)
    }

    /// Get the last message in a session
    pub async fn get_last_message(&self, session_id: Uuid) -> Result<Option<Message>> {
        let message = sqlx::query_as::<_, Message>(
            "SELECT * FROM messages WHERE session_id = ? ORDER BY sequence DESC LIMIT 1",
        )
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await
        .context("Failed to get last message")?;

        Ok(message)
    }

    /// Delete all messages in a session. Returns the paths of their
    /// attachments, whose files the caller deletes.
    pub async fn delete_by_session(&self, session_id: Uuid) -> Result<Vec<String>> {
        let paths = AttachmentRepository::new(self.pool.clone())
            .delete_owners(Doomed::MessagesOf(session_id))
            .await
            .context("Failed to delete session messages")?;

        tracing::debug!("Deleted all messages for session: {}", session_id);
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::Session;
    use crate::db::repository::SessionRepository;
    use crate::db::Database;

    #[tokio::test]
    async fn test_message_crud() {
        let db = Database::connect_in_memory()
            .await
            .expect("Failed to create database");
        db.run_migrations().await.expect("Failed to run migrations");
        let session_repo = SessionRepository::new(db.pool().clone());
        let message_repo = MessageRepository::new(db.pool().clone());

        // Create session first
        let session = Session::new(Some("Test".to_string()), Some("model".to_string()));
        session_repo
            .create(&session)
            .await
            .expect("Failed to create session");

        // Create message
        let mut message = Message::new(session.id, "user".to_string(), "Hello!".to_string(), 1);
        message_repo
            .create(&mut message)
            .await
            .expect("Failed to create message");

        // Read
        let found = message_repo
            .find_by_id(message.id)
            .await
            .expect("Failed to find");
        assert!(found.is_some());
        assert_eq!(found.unwrap().content, "Hello!");

        // Update
        let mut updated = message.clone();
        updated.content = "Updated content".to_string();
        message_repo
            .update(&updated)
            .await
            .expect("Failed to update");

        let found = message_repo
            .find_by_id(message.id)
            .await
            .expect("Failed to find");
        assert_eq!(found.unwrap().content, "Updated content");

        // Delete
        message_repo
            .delete(message.id)
            .await
            .expect("Failed to delete");
        let found = message_repo
            .find_by_id(message.id)
            .await
            .expect("Failed to find");
        assert!(found.is_none());
    }

    #[tokio::test]
    async fn test_message_list_by_session() {
        let db = Database::connect_in_memory()
            .await
            .expect("Failed to create database");
        db.run_migrations().await.expect("Failed to run migrations");
        let session_repo = SessionRepository::new(db.pool().clone());
        let message_repo = MessageRepository::new(db.pool().clone());

        let session = Session::new(Some("Test".to_string()), Some("model".to_string()));
        session_repo
            .create(&session)
            .await
            .expect("Failed to create session");

        // Create multiple messages
        for i in 0..3 {
            let mut msg = Message::new(
                session.id,
                "user".to_string(),
                format!("Message {}", i),
                i + 1,
            );
            message_repo
                .create(&mut msg)
                .await
                .expect("Failed to create message");
        }

        let messages = message_repo
            .list_by_session(session.id)
            .await
            .expect("Failed to list");
        assert_eq!(messages.len(), 3);

        let count = message_repo
            .count_by_session(session.id)
            .await
            .expect("Failed to count");
        assert_eq!(count, 3);
    }
}
