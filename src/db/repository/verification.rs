//! Trusted checks and the last verification report.

use crate::db::retry::{retry_db_sqlx, DbRetryConfig};
use anyhow::Result;
use sqlx::SqlitePool;

#[derive(Clone)]
pub struct VerificationRepository {
    pool: SqlitePool,
}

impl VerificationRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn is_trusted(&self, project: &str, hash: &str) -> Result<bool> {
        let found: Option<(i64,)> = sqlx::query_as(
            "SELECT 1 FROM verification_trust WHERE project_id = ? AND command_hash = ?",
        )
        .bind(project)
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    pub async fn trust(&self, project: &str, hash: &str, label: &str) -> Result<()> {
        let write = || {
            sqlx::query(
                "INSERT OR REPLACE INTO verification_trust \
                 (project_id, command_hash, label, created_at) VALUES (?, ?, ?, ?)",
            )
            .bind(project)
            .bind(hash)
            .bind(label)
            .bind(chrono::Utc::now().timestamp())
            .execute(&self.pool)
        };
        retry_db_sqlx(write, &DbRetryConfig::default()).await?;
        Ok(())
    }

    /// Forget every check trusted in `project`. How many there were.
    pub async fn withdraw(&self, project: &str) -> Result<u64> {
        let write = || {
            sqlx::query("DELETE FROM verification_trust WHERE project_id = ?")
                .bind(project)
                .execute(&self.pool)
        };
        let done = retry_db_sqlx(write, &DbRetryConfig::default()).await?;
        Ok(done.rows_affected())
    }

    pub async fn save_report(&self, root: &str, report: &str) -> Result<()> {
        let write = || {
            sqlx::query(
                "INSERT OR REPLACE INTO verification_reports (root, report, created_at) \
                 VALUES (?, ?, ?)",
            )
            .bind(root)
            .bind(report)
            .bind(chrono::Utc::now().timestamp())
            .execute(&self.pool)
        };
        retry_db_sqlx(write, &DbRetryConfig::default()).await?;
        Ok(())
    }

    pub async fn last_report(&self, root: &str) -> Result<Option<String>> {
        let found: Option<(String,)> =
            sqlx::query_as("SELECT report FROM verification_reports WHERE root = ?")
                .bind(root)
                .fetch_optional(&self.pool)
                .await?;
        Ok(found.map(|(report,)| report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn trust_belongs_to_one_command_in_one_project() {
        let db = crate::db::Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        let store = VerificationRepository::new(db.pool().clone());
        store.trust("p", "h", "cargo test").await.unwrap();
        store.trust("p", "h", "cargo test").await.unwrap();
        assert!(store.is_trusted("p", "h").await.unwrap());
        assert!(!store.is_trusted("p", "other").await.unwrap());
        assert!(!store.is_trusted("q", "h").await.unwrap());
        assert_eq!(store.withdraw("p").await.unwrap(), 1);
        assert!(!store.is_trusted("p", "h").await.unwrap());

        assert_eq!(store.last_report("r").await.unwrap(), None);
        store.save_report("r", "1").await.unwrap();
        store.save_report("r", "2").await.unwrap();
        assert_eq!(store.last_report("r").await.unwrap().as_deref(), Some("2"));
    }
}
