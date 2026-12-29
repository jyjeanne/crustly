//! Attachment Repository
//!
//! Rows of the images sent with messages. A row is written with its message
//! and goes with it, by cascade; the files belong to `crate::attachments`.

use crate::db::models::Attachment;
use anyhow::{Context, Result};
use sqlx::{Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

/// What a deletion removes. Attachment rows follow their message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doomed {
    /// One message.
    Message(Uuid),
    /// Every message of a session, which stays.
    MessagesOf(Uuid),
    /// A session and its messages.
    Session(Uuid),
    /// Every session, message and tracked file.
    Everything,
}

/// Repository for attachment rows
#[derive(Clone)]
pub struct AttachmentRepository {
    pool: SqlitePool,
}

impl AttachmentRepository {
    /// Create a new attachment repository
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Insert a row, within the transaction that creates its message.
    pub(super) async fn insert(
        tx: &mut Transaction<'_, Sqlite>,
        attachment: &Attachment,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO attachments (id, message_id, type, mime_type, path, size_bytes,
                                     created_at, original_name, width, height, number)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(attachment.id.to_string())
        .bind(attachment.message_id.to_string())
        .bind(&attachment.attachment_type)
        .bind(&attachment.mime_type)
        .bind(&attachment.path)
        .bind(attachment.size_bytes)
        .bind(attachment.created_at.timestamp())
        .bind(&attachment.original_name)
        .bind(attachment.width)
        .bind(attachment.height)
        .bind(attachment.number)
        .execute(&mut **tx)
        .await
        .context("Failed to create attachment")?;
        Ok(())
    }

    /// The images of a session, in the order they were sent.
    pub async fn images_of_session(&self, session_id: Uuid) -> Result<Vec<Attachment>> {
        sqlx::query_as::<_, Attachment>(
            r#"
            SELECT a.* FROM attachments a
            JOIN messages m ON m.id = a.message_id
            WHERE m.session_id = ? AND a.type = 'image'
            ORDER BY m.sequence, a.number, a.rowid
            "#,
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await
        .context("Failed to load the attachments of a session")
    }

    /// The highest attachment number used in a session, 0 when there is none.
    pub async fn highest_number(&self, session_id: Uuid) -> Result<u32> {
        let highest: Option<u32> = sqlx::query_scalar(
            r#"
            SELECT MAX(a.number) FROM attachments a
            JOIN messages m ON m.id = a.message_id
            WHERE m.session_id = ?
            "#,
        )
        .bind(session_id.to_string())
        .fetch_one(&self.pool)
        .await
        .context("Failed to read the last attachment number")?;
        Ok(highest.unwrap_or(0))
    }

    /// Every path a row names.
    pub async fn all_paths(&self) -> Result<Vec<String>> {
        sqlx::query_scalar("SELECT path FROM attachments WHERE path IS NOT NULL")
            .fetch_all(&self.pool)
            .await
            .context("Failed to list attachment paths")
    }

    /// Delete `doomed` and return the paths its attachment rows named, read
    /// in the same transaction. The caller deletes the files afterwards, so
    /// that a deletion which fails leaves every file in place.
    pub async fn delete_owners(&self, doomed: Doomed) -> Result<Vec<String>> {
        let (paths, id, deletions): (&str, Option<Uuid>, &[&str]) = match doomed {
            Doomed::Message(id) => (
                "SELECT path FROM attachments WHERE path IS NOT NULL AND message_id = ?",
                Some(id),
                &["DELETE FROM messages WHERE id = ?"],
            ),
            Doomed::MessagesOf(id) => (
                "SELECT path FROM attachments WHERE path IS NOT NULL AND message_id IN \
                 (SELECT id FROM messages WHERE session_id = ?)",
                Some(id),
                &["DELETE FROM messages WHERE session_id = ?"],
            ),
            Doomed::Session(id) => (
                "SELECT path FROM attachments WHERE path IS NOT NULL AND message_id IN \
                 (SELECT id FROM messages WHERE session_id = ?)",
                Some(id),
                &["DELETE FROM sessions WHERE id = ?"],
            ),
            Doomed::Everything => (
                "SELECT path FROM attachments WHERE path IS NOT NULL",
                None,
                &[
                    "DELETE FROM messages",
                    "DELETE FROM files",
                    "DELETE FROM sessions",
                ],
            ),
        };

        // Takes the write lock at once: a transaction that starts by reading
        // could not wait for another writer before its DELETE.
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .context("Failed to begin deletion")?;
        let mut select = sqlx::query_scalar::<_, String>(paths);
        if let Some(id) = id {
            select = select.bind(id.to_string());
        }
        let paths = select.fetch_all(&mut *tx).await?;
        for deletion in deletions {
            let mut delete = sqlx::query(*deletion);
            if let Some(id) = id {
                delete = delete.bind(id.to_string());
            }
            delete.execute(&mut *tx).await?;
        }
        tx.commit().await.context("Failed to commit deletion")?;
        Ok(paths)
    }
}
