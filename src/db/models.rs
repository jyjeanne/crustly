//! Database Models
//!
//! Data structures representing database entities.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Session model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub title: Option<String>,
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
    pub token_count: i32,
    pub total_cost: f64,
    /// Name of the LLM provider used (e.g. "ollama", "anthropic"), set lazily
    /// on the first assistant response, mirroring `model`.
    pub provider: Option<String>,
    /// The session's chat mode (`ChatMode`), `None` = the configured
    /// default. Written by `set_chat_mode` only.
    #[serde(default)]
    pub chat_mode: Option<String>,
}

/// Message model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub session_id: Uuid,
    pub role: String,
    pub content: String,
    pub sequence: i32,
    pub created_at: DateTime<Utc>,
    pub token_count: Option<i32>,
    pub cost: Option<f64>,
    /// Name of the provider that generated this message, if known.
    pub provider_name: Option<String>,
    /// Runtime performance metrics (`PerfMetrics`), JSON-serialized. `None`
    /// for providers that don't expose this level of detail.
    pub perf_metrics_json: Option<String>,
    /// Summary of the tool calls that produced this (assistant) message;
    /// see `llm::agent::project_memory::summarize_tool_calls`.
    pub tool_log: Option<String>,
    /// The reply was interrupted: shown with a warning, never replayed to
    /// the model (see migration `20261219000001_message_incomplete`).
    #[serde(default)]
    pub incomplete: bool,
    /// The chat mode the message ran in; `None` for messages older than the
    /// modes.
    #[serde(default)]
    pub chat_mode: Option<String>,
}

/// File model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct File {
    pub id: Uuid,
    pub session_id: Uuid,
    pub path: std::path::PathBuf,
    pub content: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Attachment model: an image sent with a message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub id: Uuid,
    pub message_id: Uuid,
    #[serde(rename = "type")]
    pub attachment_type: String,
    pub mime_type: Option<String>,
    /// Relative to the attachments directory, with `/` separators. Never
    /// used without `AttachmentStore`'s checks: the row could be edited.
    pub path: Option<String>,
    pub size_bytes: Option<i64>,
    pub created_at: DateTime<Utc>,
    /// The user's file name, sanitised, for display only.
    pub original_name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Number within the session, shown as `#1`, `#2`.
    pub number: Option<u32>,
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Attachment {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(Attachment {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            message_id: Uuid::parse_str(row.try_get("message_id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            attachment_type: row.try_get("type")?,
            mime_type: row.try_get("mime_type")?,
            path: row.try_get("path")?,
            size_bytes: row.try_get("size_bytes")?,
            created_at: DateTime::from_timestamp(row.try_get("created_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for created_at".into()))?,
            original_name: row.try_get("original_name")?,
            width: row.try_get("width")?,
            height: row.try_get("height")?,
            number: row.try_get("number")?,
        })
    }
}

/// Tool execution model
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ToolExecution {
    pub id: Uuid,
    pub message_id: Uuid,
    pub tool_name: String,
    pub arguments: String,      // JSON
    pub result: Option<String>, // JSON
    pub status: String,
    pub approved_at: Option<DateTime<Utc>>,
    pub executed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Compaction record: one row per context compaction event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    pub turn_range_start: i32,
    pub turn_range_end: i32,
    pub tokens_before: i32,
    pub tokens_after: i32,
    pub summary_text: String,
    pub created_at: DateTime<Utc>,
}

/// Plan model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: Uuid,
    pub session_id: Uuid,
    pub title: String,
    pub description: String,
    pub context: String,
    pub risks: String,           // JSON array of strings
    pub test_strategy: String,   // Testing strategy and approach
    pub technical_stack: String, // JSON array of strings (technologies, frameworks, tools)
    pub status: String, // Draft, PendingApproval, Approved, Rejected, InProgress, Completed, Cancelled
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub architect: Option<String>, // JSON ArchitectMeta, for Architect / Editor proposals
}

/// Execution-state enum for plan task crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanTaskStatus {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
}

impl PlanTaskStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PlanTaskStatus::Pending => "Pending",
            PlanTaskStatus::Running => "Running",
            PlanTaskStatus::Done => "Done",
            PlanTaskStatus::Failed => "Failed",
            PlanTaskStatus::Skipped => "Skipped",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            // "InProgress"/"Completed" are `crate::plan::TaskStatus`'s
            // vocabulary for the same `plan_tasks.status` column, written by
            // `PlanRepository::update`/`format_task_status`. Mapping any
            // unrecognized string to `Pending` silently treated an
            // already-completed or in-flight task written via that path as
            // needing (re)execution - fatal for `interrupted_plan_from_tasks`
            // crash recovery, which relies on `is_incomplete()`.
            "Running" | "InProgress" => PlanTaskStatus::Running,
            "Done" | "Completed" => PlanTaskStatus::Done,
            "Failed" => PlanTaskStatus::Failed,
            "Skipped" => PlanTaskStatus::Skipped,
            _ => PlanTaskStatus::Pending,
        }
    }

    pub fn is_incomplete(&self) -> bool {
        matches!(self, PlanTaskStatus::Pending | PlanTaskStatus::Running)
    }
}

/// Plan task model (DB record)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanTask {
    pub id: Uuid,
    pub plan_id: Uuid,
    pub task_order: i32,
    pub title: String,
    pub description: String,
    pub task_type: String, // Research, Edit, Create, Delete, Test, Refactor, Documentation, Configuration, Build, Other
    pub dependencies: String, // JSON array of task IDs
    pub complexity: i32,   // 1-5 scale
    pub acceptance_criteria: String, // JSON array of strings (task completion criteria)
    pub status: String,    // Pending, InProgress, Completed, Skipped, Failed, Blocked
    pub notes: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    // Execution-tracking columns (added via migration 20260503000004)
    pub started_at: Option<DateTime<Utc>>,
    pub output_summary: Option<String>,
    pub error_text: Option<String>,
    pub files: String, // JSON array of PlannedFile
}

impl PlanTask {
    /// Returns task_order as task_index (execution-tracking alias).
    pub fn task_index(&self) -> i32 {
        self.task_order
    }

    /// Parse status string as a PlanTaskStatus.
    pub fn exec_status(&self) -> PlanTaskStatus {
        PlanTaskStatus::parse(&self.status)
    }
}

/// Build crash-recovery info from a plan's task rows.
///
/// A free function here rather than an inherent method on `InterruptedPlan`
/// because it consumes DB task rows: the db layer may depend on the plan
/// domain model, never the other way around (ADR 0004) - and an inherent
/// method, wherever its impl block lives, still makes the domain type's API
/// depend on `db::models`.
pub fn interrupted_plan_from_tasks(
    plan_id: Uuid,
    tasks: &[PlanTask],
) -> Option<crate::plan::InterruptedPlan> {
    let incomplete: Vec<_> = tasks
        .iter()
        .filter(|t| t.exec_status().is_incomplete())
        .collect();
    if incomplete.is_empty() {
        return None;
    }
    let resume_at = incomplete
        .iter()
        .map(|t| t.task_order as usize)
        .min()
        .unwrap_or(0);
    Some(crate::plan::InterruptedPlan {
        plan_id,
        resume_at_index: resume_at,
        total_tasks: tasks.len(),
    })
}

impl Session {
    /// Create a new session
    pub fn new(title: Option<String>, model: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title,
            model,
            created_at: now,
            updated_at: now,
            archived_at: None,
            token_count: 0,
            total_cost: 0.0,
            provider: None,
            chat_mode: None,
        }
    }

    /// Check if the session is archived
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

impl Message {
    /// Create a new message
    pub fn new(session_id: Uuid, role: String, content: String, sequence: i32) -> Self {
        Self {
            id: Uuid::new_v4(),
            session_id,
            role,
            content,
            sequence,
            created_at: Utc::now(),
            token_count: None,
            cost: None,
            provider_name: None,
            perf_metrics_json: None,
            tool_log: None,
            incomplete: false,
            chat_mode: None,
        }
    }
}

impl File {
    /// Create a new file record
    pub fn new(session_id: Uuid, path: std::path::PathBuf, content: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            session_id,
            path,
            content,
            created_at: now,
            updated_at: now,
        }
    }
}

// Manual FromRow implementations to handle type conversions
impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Session {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(Session {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            title: row.try_get("title")?,
            model: row.try_get("model")?,
            created_at: DateTime::from_timestamp(row.try_get("created_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for created_at".into()))?,
            updated_at: DateTime::from_timestamp(row.try_get("updated_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for updated_at".into()))?,
            archived_at: row
                .try_get::<Option<i64>, _>("archived_at")?
                .and_then(|ts| DateTime::from_timestamp(ts, 0)),
            token_count: row.try_get("token_count")?,
            total_cost: row.try_get("total_cost")?,
            provider: row.try_get("provider")?,
            chat_mode: row.try_get("chat_mode")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Message {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(Message {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            session_id: Uuid::parse_str(row.try_get("session_id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            role: row.try_get("role")?,
            content: row.try_get("content")?,
            sequence: row.try_get("sequence")?,
            created_at: DateTime::from_timestamp(row.try_get("created_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for created_at".into()))?,
            token_count: row.try_get("token_count")?,
            cost: row.try_get("cost")?,
            provider_name: row.try_get("provider_name")?,
            perf_metrics_json: row.try_get("perf_metrics_json")?,
            tool_log: row.try_get("tool_log")?,
            incomplete: row
                .try_get::<Option<i64>, _>("incomplete")
                .ok()
                .flatten()
                .unwrap_or(0)
                != 0,
            chat_mode: row.try_get("chat_mode")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for File {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(File {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            session_id: Uuid::parse_str(row.try_get("session_id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            path: std::path::PathBuf::from(row.try_get::<String, _>("path")?),
            content: row.try_get("content")?,
            created_at: DateTime::from_timestamp(row.try_get("created_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for created_at".into()))?,
            updated_at: DateTime::from_timestamp(row.try_get("updated_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for updated_at".into()))?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Plan {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(Plan {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            session_id: Uuid::parse_str(row.try_get("session_id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            title: row.try_get("title")?,
            description: row.try_get("description")?,
            context: row.try_get("context")?,
            risks: row.try_get("risks")?,
            test_strategy: row.try_get("test_strategy")?,
            technical_stack: row.try_get("technical_stack")?,
            status: row.try_get("status")?,
            created_at: DateTime::from_timestamp(row.try_get("created_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for created_at".into()))?,
            updated_at: DateTime::from_timestamp(row.try_get("updated_at")?, 0)
                .ok_or_else(|| sqlx::Error::Decode("Invalid timestamp for updated_at".into()))?,
            approved_at: row
                .try_get::<Option<i64>, _>("approved_at")?
                .and_then(|ts| DateTime::from_timestamp(ts, 0)),
            architect: row.try_get("architect")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for PlanTask {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;

        Ok(PlanTask {
            id: Uuid::parse_str(row.try_get("id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            plan_id: Uuid::parse_str(row.try_get("plan_id")?)
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            task_order: row.try_get("task_order")?,
            title: row.try_get("title")?,
            description: row.try_get("description")?,
            task_type: row.try_get("task_type")?,
            dependencies: row.try_get("dependencies")?,
            complexity: row.try_get("complexity")?,
            acceptance_criteria: row.try_get("acceptance_criteria")?,
            status: row.try_get("status")?,
            notes: row.try_get("notes")?,
            completed_at: row
                .try_get::<Option<i64>, _>("completed_at")?
                .and_then(|ts| DateTime::from_timestamp(ts, 0)),
            started_at: row
                .try_get::<Option<i64>, _>("started_at")
                .unwrap_or(None)
                .and_then(|ts| DateTime::from_timestamp(ts, 0)),
            output_summary: row.try_get("output_summary").unwrap_or(None),
            error_text: row.try_get("error_text").unwrap_or(None),
            files: row.try_get("files")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_new() {
        let session = Session::new(
            Some("Test Session".to_string()),
            Some("claude-sonnet-4-5".to_string()),
        );

        assert_eq!(session.title, Some("Test Session".to_string()));
        assert_eq!(session.model, Some("claude-sonnet-4-5".to_string()));
        assert_eq!(session.token_count, 0);
        assert!(!session.is_archived());
    }

    #[test]
    fn test_message_new() {
        let session_id = Uuid::new_v4();
        let message = Message::new(session_id, "user".to_string(), "Hello!".to_string(), 1);

        assert_eq!(message.session_id, session_id);
        assert_eq!(message.role, "user");
        assert_eq!(message.content, "Hello!");
        assert_eq!(message.sequence, 1);
        assert!(message.token_count.is_none());
    }

    #[test]
    fn test_file_new() {
        let session_id = Uuid::new_v4();
        let path = std::path::PathBuf::from("/path/to/file.rs");
        let file = File::new(session_id, path.clone(), None);

        assert_eq!(file.session_id, session_id);
        assert_eq!(file.path, path);
        assert!(file.content.is_none());
    }

    #[test]
    fn test_session_archived() {
        let mut session = Session::new(Some("Test".to_string()), Some("model".to_string()));

        assert!(!session.is_archived());

        session.archived_at = Some(Utc::now());
        assert!(session.is_archived());
    }
}
