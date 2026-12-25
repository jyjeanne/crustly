//! The tool the architect hands in its proposal with
//! (docs/architect-editor.md §6.2).
//!
//! It is not in the ordinary registry: the workflow makes one per run and
//! registers it in the architect's own copy, so no other request carries its
//! schema. An instance keeps the accepted draft for the workflow to collect,
//! and nothing the model sends can say more than "here is a draft".

use super::error::Result;
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use crate::llm::agent::profiles::SUBMIT_TOOL;
use crate::llm::agent::proposal::{
    CheckedDraft, ProposalDraft, Validation, MAX_INSTRUCTIONS_CHARS, MAX_STEPS, MAX_SUMMARY_CHARS,
    MAX_TITLE_CHARS,
};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Submissions refused before the phase gives up.
pub const MAX_REJECTIONS: usize = 3;

/// Why the `[security]` policy refuses to edit a path, if it does.
pub type PathPolicy = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// What the submissions of one run led to.
#[derive(Default)]
pub struct Submission {
    accepted: Mutex<Option<CheckedDraft>>,
    /// The errors of each refused draft.
    rejected: Mutex<Vec<Vec<String>>>,
    /// Set when there is nothing more to submit; it ends the run.
    ended: Arc<AtomicBool>,
}

impl Submission {
    pub fn ended(&self) -> Arc<AtomicBool> {
        self.ended.clone()
    }

    pub fn take_accepted(&self) -> Option<CheckedDraft> {
        self.accepted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }

    /// Whether too many drafts were refused to accept another one.
    pub fn gave_up(&self) -> bool {
        let rejected = self.rejected.lock().unwrap_or_else(|e| e.into_inner());
        rejected.len() >= MAX_REJECTIONS
    }

    /// Why the last refused draft was refused, if any was.
    pub fn last_errors(&self) -> Option<Vec<String>> {
        let rejected = self.rejected.lock().unwrap_or_else(|e| e.into_inner());
        rejected.last().cloned()
    }
}

pub struct SubmitProposalTool {
    pub submission: Arc<Submission>,
    /// Checks a path as an edit of it would be checked.
    pub denied: PathPolicy,
    /// Files known to have been read before this run (absolute, resolved).
    pub read_before: HashSet<PathBuf>,
    /// Files with uncommitted changes (absolute, resolved).
    pub uncommitted: HashSet<PathBuf>,
}

#[async_trait]
impl Tool for SubmitProposalTool {
    fn name(&self) -> &str {
        SUBMIT_TOOL
    }

    fn description(&self) -> &str {
        "Submit the finished proposal for the user's review. Checked at once: if it is refused, \
         correct every error listed and submit the whole proposal again."
    }

    fn input_schema(&self) -> Value {
        let texts = |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });
        let title = format!("At most {MAX_TITLE_CHARS} characters");
        json!({
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": title },
                "summary": {
                    "type": "string",
                    "description": format!("What changes and why. At most {MAX_SUMMARY_CHARS} characters")
                },
                "steps": {
                    "type": "array",
                    "description": format!("1 to {MAX_STEPS} steps, in order"),
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": { "type": "string", "description": title },
                            "instructions": {
                                "type": "string",
                                "description": format!(
                                    "Everything the editor needs: it sees nothing else you found. \
                                     At most {MAX_INSTRUCTIONS_CHARS} characters: describe the \
                                     change instead of writing whole files, or split the step"
                                )
                            },
                            "files": {
                                "type": "array",
                                "description": "Every file the step changes",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "path": {
                                            "type": "string",
                                            "description": "Relative to the working directory"
                                        },
                                        "operation": {
                                            "type": "string",
                                            "enum": ["create", "modify", "delete"]
                                        }
                                    },
                                    "required": ["path", "operation"]
                                }
                            },
                            "depends_on": {
                                "type": "array",
                                "items": { "type": "integer" },
                                "description": "Numbers of earlier steps, from 1"
                            },
                            "acceptance_criteria": {
                                "type": "array",
                                "items": { "type": "string" }
                            }
                        },
                        "required": ["title", "instructions", "files"]
                    }
                },
                "out_of_scope": texts("What the change deliberately leaves out"),
                "assumptions": texts("What you took for granted"),
                "open_questions": texts("What the user should decide"),
                "risks": texts("What could go wrong"),
                "suggested_checks": texts("Commands to try. Shown to the user, never run")
            },
            "required": ["title", "summary", "steps"]
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        Vec::new()
    }

    fn is_read_only(&self, _input: &Value) -> bool {
        // It hands the proposal to Crustly and writes no file.
        true
    }

    fn requires_approval(&self) -> bool {
        false
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        // The first accepted draft is the proposal; a second one in the same
        // reply changes nothing.
        if self.submission.ended.load(Ordering::SeqCst) {
            return Ok(ToolResult::error(
                "A proposal was already handed in.".into(),
            ));
        }
        let mut read = self.read_before.clone();
        read.extend(context.file_read_cache.paths().into_iter().map(|(p, _)| {
            super::sandbox::resolve_in(&p.to_string_lossy(), &context.working_directory)
        }));
        let checked = match serde_json::from_value::<ProposalDraft>(input) {
            Ok(draft) => Validation {
                root: &context.working_directory,
                denied: &|path| (self.denied)(path),
                read: &read,
                uncommitted: &self.uncommitted,
            }
            .check(draft),
            Err(e) => Err(vec![e.to_string()]),
        };
        match checked {
            Ok(draft) => {
                *self
                    .submission
                    .accepted
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(draft);
                self.submission.ended.store(true, Ordering::SeqCst);
                Ok(ToolResult::success(
                    "Proposal accepted for the user's review.".to_string(),
                ))
            }
            Err(errors) => {
                let count = {
                    let mut rejected = self
                        .submission
                        .rejected
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    rejected.push(errors.clone());
                    rejected.len()
                };
                if count >= MAX_REJECTIONS {
                    self.submission.ended.store(true, Ordering::SeqCst);
                }
                Ok(ToolResult::error(format!(
                    "The proposal was refused:\n- {}",
                    errors.join("\n- ")
                )))
            }
        }
    }
}
