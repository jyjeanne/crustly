//! Checkpoints, recorded changes and git operations.

use crate::db::retry::{retry_db_sqlx, DbRetryConfig};
use crate::git::repo::HeadState;
use crate::git::{Checkpoint, CheckpointStatus, OperationKind, RecordedChange};
use crate::llm::agent::edit_set::{Change, Source};
use anyhow::{Context, Result};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use std::path::Path;
use uuid::Uuid;

#[derive(Clone)]
pub struct GitRepository {
    pool: SqlitePool,
}

fn status_name(status: CheckpointStatus) -> &'static str {
    match status {
        CheckpointStatus::Open => "open",
        CheckpointStatus::Closed => "closed",
        CheckpointStatus::Undone => "undone",
    }
}

fn checkpoint(row: &SqliteRow) -> Result<Checkpoint> {
    let text = |name: &str| -> Result<String> { Ok(row.try_get(name)?) };
    let optional = |name: &str| -> Result<Option<String>> { Ok(row.try_get(name)?) };
    let head = match (optional("head_ref")?, optional("head_commit")?) {
        (Some(name), Some(commit)) => HeadState::Branch { name, commit },
        (Some(name), None) => HeadState::Unborn { name },
        (None, commit) => HeadState::Detached {
            commit: commit.unwrap_or_default(),
        },
    };
    Ok(Checkpoint {
        id: text("id")?.parse()?,
        session_id: text("session_id")?.parse()?,
        plan_id: optional("plan_id")?.map(|id| id.parse()).transpose()?,
        worktree: text("worktree")?.into(),
        head,
        label: text("label")?,
        missing: serde_json::from_str(&text("missing")?)?,
        status: match text("status")?.as_str() {
            "open" => CheckpointStatus::Open,
            "undone" => CheckpointStatus::Undone,
            _ => CheckpointStatus::Closed,
        },
        created_at: row.try_get("created_at")?,
    })
}

fn change(row: &SqliteRow) -> Result<RecordedChange> {
    let text = |name: &str| -> Result<String> { Ok(row.try_get(name)?) };
    let id = |name: &str| -> Result<Option<Uuid>> {
        let id: Option<String> = row.try_get(name)?;
        Ok(id.map(|id| id.parse()).transpose()?)
    };
    Ok(RecordedChange {
        checkpoint: text("checkpoint_id")?.parse()?,
        change: Change {
            path: text("path")?,
            before: serde_json::from_str(&text("before_state")?)?,
            after: serde_json::from_str(&text("after_state")?)?,
            source: match text("source")?.as_str() {
                "tool" => Source::Tool,
                _ => Source::Shell,
            },
            broken: row.try_get("broken")?,
            discarded: row
                .try_get::<Option<String>, _>("discarded_state")?
                .map(|text| serde_json::from_str(&text))
                .transpose()?,
        },
        outside_scope: row.try_get("outside_scope")?,
        plan_task_id: id("plan_task_id")?,
        committed_in: row.try_get("committed_in")?,
    })
}

impl GitRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, checkpoint: &Checkpoint) -> Result<()> {
        let missing = serde_json::to_string(&checkpoint.missing)?;
        let run = || {
            sqlx::query(
                "INSERT INTO git_checkpoints (id, session_id, plan_id, worktree, head_ref, \
                 head_commit, label, missing, status, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(checkpoint.id.to_string())
            .bind(checkpoint.session_id.to_string())
            .bind(checkpoint.plan_id.map(|id| id.to_string()))
            .bind(checkpoint.worktree.to_string_lossy().into_owned())
            .bind(checkpoint.head.branch())
            .bind(checkpoint.head.commit())
            .bind(&checkpoint.label)
            .bind(&missing)
            .bind(status_name(checkpoint.status))
            .bind(checkpoint.created_at)
            .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default())
            .await
            .context("could not store the checkpoint")?;
        Ok(())
    }

    pub async fn set_status(&self, id: Uuid, status: CheckpointStatus) -> Result<()> {
        let run = || {
            sqlx::query("UPDATE git_checkpoints SET status = ? WHERE id = ?")
                .bind(status_name(status))
                .bind(id.to_string())
                .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default()).await?;
        Ok(())
    }

    /// Close a checkpoint that a plan still has open.
    pub async fn close_if_open(&self, id: Uuid) -> Result<()> {
        let run = || {
            sqlx::query(
                "UPDATE git_checkpoints SET status = 'closed' WHERE id = ? AND status = 'open'",
            )
            .bind(id.to_string())
            .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default()).await?;
        Ok(())
    }

    /// Store changes as they are now, replacing what was known of the paths.
    pub async fn save_changes(&self, changes: &[RecordedChange]) -> Result<()> {
        for recorded in changes {
            let change = &recorded.change;
            let before = serde_json::to_string(&change.before)?;
            let after = serde_json::to_string(&change.after)?;
            let discarded = change.discarded.as_ref().map(serde_json::to_string);
            let discarded = discarded.transpose()?;
            let run = || {
                sqlx::query(
                    "INSERT INTO git_changes (checkpoint_id, path, before_state, after_state, \
                     source, broken, outside_scope, plan_task_id, discarded_state) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
                     ON CONFLICT (checkpoint_id, path) DO UPDATE SET \
                     before_state = excluded.before_state, after_state = excluded.after_state, \
                     source = excluded.source, broken = excluded.broken, \
                     outside_scope = excluded.outside_scope, \
                     plan_task_id = excluded.plan_task_id, \
                     discarded_state = excluded.discarded_state, committed_in = NULL",
                )
                .bind(recorded.checkpoint.to_string())
                .bind(&change.path)
                .bind(&before)
                .bind(&after)
                .bind(match change.source {
                    Source::Tool => "tool",
                    Source::Shell => "shell",
                })
                .bind(change.broken)
                .bind(recorded.outside_scope)
                .bind(recorded.plan_task_id.map(|id| id.to_string()))
                .bind(&discarded)
                .execute(&self.pool)
            };
            retry_db_sqlx(run, &DbRetryConfig::default())
                .await
                .context("could not store a recorded change")?;
        }
        Ok(())
    }

    /// The checkpoints of a working tree, oldest first.
    pub async fn checkpoints(&self, worktree: &Path) -> Result<Vec<Checkpoint>> {
        sqlx::query("SELECT * FROM git_checkpoints WHERE worktree = ? ORDER BY created_at, rowid")
            .bind(worktree.to_string_lossy().into_owned())
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(checkpoint)
            .collect()
    }

    /// The changes recorded with the checkpoints of a session in a working
    /// tree, in the order of the checkpoints.
    pub async fn changes(&self, session: Uuid, worktree: &Path) -> Result<Vec<RecordedChange>> {
        sqlx::query(
            "SELECT ch.* FROM git_changes ch JOIN git_checkpoints cp ON cp.id = ch.checkpoint_id \
             WHERE cp.session_id = ? AND cp.worktree = ? \
             ORDER BY cp.created_at, cp.rowid, ch.path",
        )
        .bind(session.to_string())
        .bind(worktree.to_string_lossy().into_owned())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(change)
        .collect()
    }

    pub async fn changes_of(&self, checkpoint: Uuid) -> Result<Vec<RecordedChange>> {
        sqlx::query("SELECT * FROM git_changes WHERE checkpoint_id = ? ORDER BY path")
            .bind(checkpoint.to_string())
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(change)
            .collect()
    }

    /// The checkpoint a plan's earlier steps opened.
    pub async fn open_for_plan(&self, plan: Uuid, worktree: &Path) -> Result<Option<Checkpoint>> {
        sqlx::query(
            "SELECT * FROM git_checkpoints WHERE plan_id = ? AND worktree = ? AND status = 'open' \
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )
        .bind(plan.to_string())
        .bind(worktree.to_string_lossy().into_owned())
        .fetch_optional(&self.pool)
        .await?
        .as_ref()
        .map(checkpoint)
        .transpose()
    }

    /// Whether a plan still has steps to run.
    pub async fn plan_is_unfinished(&self, plan: Uuid) -> Result<bool> {
        let status: Option<String> = sqlx::query_scalar("SELECT status FROM plans WHERE id = ?")
            .bind(plan.to_string())
            .fetch_optional(&self.pool)
            .await?;
        Ok(status
            .is_some_and(|s| matches!(s.as_str(), "PendingApproval" | "Approved" | "InProgress")))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        let run = || {
            sqlx::query("DELETE FROM git_checkpoints WHERE id = ?")
                .bind(id.to_string())
                .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default()).await?;
        Ok(())
    }

    /// Which of `ids` have a row, in any working tree.
    pub async fn exists(&self, id: Uuid) -> Result<bool> {
        let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM git_checkpoints WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await?;
        Ok(found.is_some())
    }

    /// Mark the changes of `session` to `paths` as part of `commit`.
    pub async fn mark_committed(
        &self,
        session: Uuid,
        worktree: &Path,
        paths: &[String],
        commit: &str,
    ) -> Result<()> {
        for path in paths {
            let run = || {
                sqlx::query(
                    "UPDATE git_changes SET committed_in = ? WHERE path = ? \
                     AND committed_in IS NULL AND checkpoint_id IN \
                     (SELECT id FROM git_checkpoints WHERE session_id = ? AND worktree = ?)",
                )
                .bind(commit)
                .bind(path)
                .bind(session.to_string())
                .bind(worktree.to_string_lossy().into_owned())
                .execute(&self.pool)
            };
            retry_db_sqlx(run, &DbRetryConfig::default()).await?;
        }
        Ok(())
    }

    /// Record that an operation starts (GIT-25).
    pub async fn start_operation(
        &self,
        kind: OperationKind,
        checkpoint: Option<Uuid>,
        worktree: &Path,
        detail: &serde_json::Value,
    ) -> Result<Uuid> {
        let id = Uuid::new_v4();
        let detail = detail.to_string();
        let run = || {
            sqlx::query(
                "INSERT INTO git_operations (id, checkpoint_id, worktree, kind, status, detail, \
                 created_at) VALUES (?, ?, ?, ?, 'started', ?, ?)",
            )
            .bind(id.to_string())
            .bind(checkpoint.map(|id| id.to_string()))
            .bind(worktree.to_string_lossy().into_owned())
            .bind(kind.name())
            .bind(&detail)
            .bind(chrono::Utc::now().timestamp())
            .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default())
            .await
            .context("could not record the operation")?;
        Ok(id)
    }

    pub async fn end_operation(
        &self,
        id: Uuid,
        done: bool,
        detail: &serde_json::Value,
    ) -> Result<()> {
        let detail = detail.to_string();
        let run = || {
            sqlx::query("UPDATE git_operations SET status = ?, detail = ? WHERE id = ?")
                .bind(if done { "done" } else { "failed" })
                .bind(&detail)
                .bind(id.to_string())
                .execute(&self.pool)
        };
        retry_db_sqlx(run, &DbRetryConfig::default()).await?;
        Ok(())
    }

    /// Operations that started in a working tree and never ended.
    pub async fn unfinished(
        &self,
        worktree: &Path,
    ) -> Result<Vec<(Uuid, String, serde_json::Value)>> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT id, kind, detail FROM git_operations \
             WHERE worktree = ? AND status = 'started' ORDER BY created_at",
        )
        .bind(worktree.to_string_lossy().into_owned())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|(id, kind, detail)| Ok((id.parse()?, kind, serde_json::from_str(&detail)?)))
            .collect()
    }

    /// Whether `commit` was made through Crustly.
    pub async fn made(&self, commit: &str, worktree: &Path) -> Result<bool> {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM git_operations WHERE worktree = ? AND status = 'done' \
             AND kind IN ('commit', 'revert') AND json_extract(detail, '$.commit') = ? LIMIT 1",
        )
        .bind(worktree.to_string_lossy().into_owned())
        .bind(commit)
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }
}
