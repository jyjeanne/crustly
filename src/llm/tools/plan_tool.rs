//! Plan Management Tool
//!
//! Allows the LLM to create, update, and manage structured plans for complex tasks.

use super::error::{Result, ToolError};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use crate::llm::agent::proposal::{FileDraft, Validation};
use crate::plan::{PlanDocument, PlanStatus, PlanTask, TaskType, ToolCall as PlanToolCall};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// Plan management tool
pub struct PlanTool;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
enum PlanOperation {
    /// Create a new plan.
    ///
    /// Only `title` is required. `description` (and the rest) default to
    /// empty: small local models routinely omit them, and a hard serde
    /// failure over a missing description sent one model into a
    /// retry-until-the-loop-breaker-killed-it spiral (three
    /// `plan(create)` attempts, each "missing field `description`",
    /// before it finally got one through). A thin plan the user can read
    /// beats no plan.
    Create {
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        context: String,
        #[serde(default)]
        risks: Vec<String>,
        #[serde(default)]
        test_strategy: String,
        #[serde(default)]
        technical_stack: Vec<String>,
    },
    /// Add a task to the current plan.
    ///
    /// Only `title` is required, for the same reason as `Create`:
    /// requiring `description` AND `task_type` meant a model that omitted
    /// both needed multiple corrected retries, and retries share a loop
    /// signature (same title) - the loop breaker killed the plan after
    /// task 1 of 5. `task_type` defaults to "other"; `execute` already
    /// maps any unknown string to `TaskType::Other`.
    AddTask {
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default = "default_task_type")]
        task_type: String,
        #[serde(default)]
        dependencies: Vec<usize>, // Task order numbers
        #[serde(default = "default_complexity")]
        complexity: u8,
        #[serde(default)]
        acceptance_criteria: Vec<String>,
        /// The files the task changes: in `auto_plan`, only those are
        /// written without a prompt.
        #[serde(default)]
        files: Vec<FileDraft>,
    },
    /// Update plan metadata
    UpdatePlan {
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        context: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        risks: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        test_strategy: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        technical_stack: Option<Vec<String>>,
    },
    /// Mark plan as ready for review
    Finalize,
    /// Get current plan status
    Status,
    /// Get the next task to execute
    NextTask,
    /// Start executing a specific task
    StartTask { task_order: usize },
    /// Complete a task execution with results
    CompleteTask {
        task_order: usize,
        success: bool,
        output: String,
        #[serde(default)]
        artifacts: Vec<String>,
    },
    /// Add reflection notes after task execution
    Reflect {
        task_order: usize,
        reflection: String,
        #[serde(default)]
        should_retry: bool,
        #[serde(default)]
        adjustment_needed: Option<String>,
    },
    /// Record a tool call for the current task
    RecordToolCall {
        task_order: usize,
        tool_name: String,
        input: serde_json::Value,
        output: Option<String>,
        success: bool,
    },
    /// Skip a task with reason
    SkipTask { task_order: usize, reason: String },
    /// Get execution summary
    Summary,
}

/// The tasks that will edit files but do not say which, as `#1`, `#3`.
fn tasks_without_files(plan: &PlanDocument) -> Vec<String> {
    plan.tasks
        .iter()
        .filter(|task| {
            task.files.is_empty()
                && matches!(
                    task.task_type,
                    TaskType::Edit
                        | TaskType::Create
                        | TaskType::Delete
                        | TaskType::Refactor
                        | TaskType::Documentation
                        | TaskType::Configuration
                )
        })
        .map(|task| format!("#{}", task.order))
        .collect()
}

fn default_complexity() -> u8 {
    3
}

fn default_task_type() -> String {
    "other".to_string()
}

/// Validate plan file path for security
/// Prevents symlink attacks and path traversal
fn validate_plan_file_path(path: &Path, working_dir: &Path) -> Result<()> {
    // Check if path is absolute and within working directory
    if !path.starts_with(working_dir) {
        return Err(ToolError::InvalidInput(
            "Plan file must be within working directory".to_string(),
        ));
    }

    // Check for symlinks (security risk)
    if path.exists() {
        let metadata = std::fs::symlink_metadata(path).map_err(ToolError::Io)?;
        if metadata.is_symlink() {
            return Err(ToolError::InvalidInput(
                "Plan file cannot be a symlink (security restriction)".to_string(),
            ));
        }
    }

    // Verify filename matches pattern .crustly_plan_{uuid}.json (no traversal)
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ToolError::InvalidInput("Invalid plan filename".to_string()))?;

    if !file_name.starts_with(".crustly_plan_") || !file_name.ends_with(".json") {
        return Err(ToolError::InvalidInput(
            "Plan filename must match pattern .crustly_plan_{session_id}.json".to_string(),
        ));
    }

    // Extract and validate UUID portion
    let uuid_part = &file_name[14..file_name.len() - 5]; // Remove ".crustly_plan_" and ".json"
    uuid::Uuid::parse_str(uuid_part).map_err(|_| {
        ToolError::InvalidInput("Plan filename must contain a valid UUID".to_string())
    })?;

    Ok(())
}

/// Maximum plan file size (10MB)
const MAX_PLAN_FILE_SIZE: u64 = 10 * 1024 * 1024;

/// Input validation limits
const MAX_TITLE_LENGTH: usize = 200;
const MAX_DESCRIPTION_LENGTH: usize = 5000;
const MAX_CONTEXT_LENGTH: usize = 5000;

/// Validate string input
fn validate_string(s: &str, max_len: usize, field_name: &str) -> Result<()> {
    if s.is_empty() || s.trim().is_empty() {
        return Err(ToolError::InvalidInput(format!(
            "{} cannot be empty",
            field_name
        )));
    }

    if s.len() > max_len {
        return Err(ToolError::InvalidInput(format!(
            "{} exceeds maximum length of {} characters (got {})",
            field_name,
            max_len,
            s.len()
        )));
    }

    Ok(())
}

#[async_trait]
impl Tool for PlanTool {
    fn name(&self) -> &str {
        "plan"
    }

    fn description(&self) -> &str {
        "Manage structured task plans with full plan-and-execute capabilities. Create plans, add tasks, \
         execute them step-by-step, reflect on results, and adjust as needed. Supports dependency tracking, \
         execution history, and automatic retry logic."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["create", "add_task", "update_plan", "finalize", "status", "next_task", "start_task", "complete_task", "reflect", "record_tool_call", "skip_task", "summary"],
                    "description": "Operation to perform: create/add_task/update_plan for planning, next_task/start_task/complete_task/reflect for execution, summary for status"
                },
                "title": {
                    "type": "string",
                    "description": "Plan or task title (for create/add_task)"
                },
                "description": {
                    "type": "string",
                    "description": "Plan or task description (for create/add_task/update_plan). Optional but strongly encouraged - defaults to empty"
                },
                "context": {
                    "type": "string",
                    "description": "Context and assumptions (for create/update_plan)"
                },
                "risks": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Identified risks and unknowns (for create/update_plan)"
                },
                "test_strategy": {
                    "type": "string",
                    "description": "Testing strategy and approach for the plan (for create/update_plan)"
                },
                "technical_stack": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Technologies, frameworks, and tools used (for create/update_plan)"
                },
                "task_type": {
                    "type": "string",
                    "enum": ["research", "edit", "create", "delete", "test", "refactor", "documentation", "configuration", "build", "other"],
                    "description": "Type of task (for add_task). Optional - defaults to \"other\""
                },
                "dependencies": {
                    "type": "array",
                    "items": { "type": "integer" },
                    "description": "Task order numbers that must complete first (for add_task)"
                },
                "complexity": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 5,
                    "default": 3,
                    "description": "Task complexity from 1 (simple) to 5 (very complex)"
                },
                "acceptance_criteria": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Acceptance criteria for task completion (for add_task). Strongly recommended: 2-3 concrete, checkable conditions (a file exists, a command succeeds, a behavior is observable). They are shown again at start_task and echoed at complete_task as the definition of done"
                },
                "files": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string" },
                            "operation": { "type": "string", "enum": ["create", "modify", "delete"] }
                        },
                        "required": ["path", "operation"]
                    },
                    "description": "Every file the task changes (for add_task). Changing any other file asks the user"
                },
                "task_order": {
                    "type": "integer",
                    "minimum": 1,
                    "description": "Task number to operate on (for start_task/complete_task/reflect/skip_task)"
                },
                "success": {
                    "type": "boolean",
                    "description": "Whether the task execution was successful (for complete_task)"
                },
                "output": {
                    "type": "string",
                    "description": "Output/result of task execution (for complete_task)"
                },
                "artifacts": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "File paths or other artifacts produced (for complete_task)"
                },
                "reflection": {
                    "type": "string",
                    "description": "LLM reflection on task execution results (for reflect)"
                },
                "should_retry": {
                    "type": "boolean",
                    "description": "Whether to retry the task (for reflect)"
                },
                "adjustment_needed": {
                    "type": "string",
                    "description": "Description of plan adjustment needed (for reflect)"
                },
                "tool_name": {
                    "type": "string",
                    "description": "Name of tool that was called (for record_tool_call)"
                },
                "input": {
                    "type": "object",
                    "description": "Input passed to the tool (for record_tool_call)"
                },
                "reason": {
                    "type": "string",
                    "description": "Reason for skipping task (for skip_task)"
                }
            },
            "required": ["operation"]
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        vec![ToolCapability::PlanManagement]
    }

    fn requires_approval(&self) -> bool {
        false // Plan management doesn't require approval, only viewing/creation
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        let _: PlanOperation = serde_json::from_value(input.clone())
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {}", e)))?;
        Ok(())
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let operation: PlanOperation = serde_json::from_value(input)?;

        // Load or create plan state from context (session-scoped)
        let plan_filename = format!(".crustly_plan_{}.json", context.session_id);
        let plan_file = context.working_directory.join(&plan_filename);

        // Security: Validate plan file path
        validate_plan_file_path(&plan_file, &context.working_directory)?;

        // Load existing plan with security checks
        let mut plan: Option<PlanDocument> = if plan_file.exists() {
            // Security: Check file size before reading
            let metadata = tokio::fs::metadata(&plan_file)
                .await
                .map_err(ToolError::Io)?;

            if metadata.len() > MAX_PLAN_FILE_SIZE {
                return Err(ToolError::InvalidInput(format!(
                    "Plan file too large: {} bytes (max: {} bytes)",
                    metadata.len(),
                    MAX_PLAN_FILE_SIZE
                )));
            }

            let content = tokio::fs::read_to_string(&plan_file)
                .await
                .map_err(ToolError::Io)?;

            Some(serde_json::from_str(&content).map_err(|e| {
                ToolError::InvalidInput(format!("Failed to parse plan file: {}", e))
            })?)
        } else {
            None
        };

        let result = match operation {
            PlanOperation::Create {
                title,
                description,
                context: ctx,
                risks,
                test_strategy,
                technical_stack,
            } => {
                // Validate inputs. Description is optional (see the
                // PlanOperation::Create doc comment) - only length-check it
                // when provided, same as context.
                validate_string(&title, MAX_TITLE_LENGTH, "Plan title")?;
                if !description.is_empty() {
                    validate_string(&description, MAX_DESCRIPTION_LENGTH, "Plan description")?;
                }
                if !ctx.is_empty() {
                    validate_string(&ctx, MAX_CONTEXT_LENGTH, "Plan context")?;
                }

                // Check if plan exists
                if let Some(existing_plan) = plan.as_ref() {
                    // Allow replacing a plan that is over, and empty Draft plans
                    // (likely stale/abandoned)
                    if existing_plan.status.is_terminal()
                        || (existing_plan.status == PlanStatus::Draft
                            && existing_plan.tasks.is_empty())
                    {
                        tracing::info!(
                            "📝 Replacing plan '{}' with new plan '{}'",
                            existing_plan.title,
                            title
                        );
                        // Continue to create new plan (will replace existing)
                    } else {
                        // Don't allow replacing plans with tasks or in other states
                        return Ok(ToolResult::error(format!(
                            "A plan already exists: '{}' ({:?}, {} tasks). Use 'update_plan' to modify it or 'finalize' to complete it.",
                            existing_plan.title,
                            existing_plan.status,
                            existing_plan.tasks.len()
                        )));
                    }
                }

                let mut new_plan =
                    PlanDocument::new(context.session_id, title.clone(), description);
                new_plan.context = ctx;
                new_plan.risks = risks;
                new_plan.test_strategy = test_strategy;
                new_plan.technical_stack = technical_stack;
                new_plan.status = PlanStatus::Draft;

                plan = Some(new_plan.clone());

                format!(
                    "✓ Created new plan: '{}'\n\nNext steps:\n\
                     1. Use 'add_task' to add tasks to the plan\n\
                     2. Use 'finalize' when ready for user review",
                    title
                )
            }

            PlanOperation::AddTask {
                title,
                description,
                task_type,
                dependencies,
                complexity,
                acceptance_criteria,
                files,
            } => {
                // Validate inputs. Description is optional (see the
                // PlanOperation::AddTask doc comment) - only length-check it
                // when provided.
                validate_string(&title, MAX_TITLE_LENGTH, "Task title")?;
                if !description.is_empty() {
                    validate_string(&description, MAX_DESCRIPTION_LENGTH, "Task description")?;
                }

                let current_plan = plan.as_mut().ok_or_else(|| {
                    ToolError::InvalidInput(
                        "No active plan. Create a plan first with 'create' operation.".to_string(),
                    )
                })?;

                // Parse task type
                let parsed_type = match task_type.to_lowercase().as_str() {
                    "research" => TaskType::Research,
                    "edit" => TaskType::Edit,
                    "create" => TaskType::Create,
                    "delete" => TaskType::Delete,
                    "test" => TaskType::Test,
                    "refactor" => TaskType::Refactor,
                    "documentation" => TaskType::Documentation,
                    "configuration" => TaskType::Configuration,
                    "build" => TaskType::Build,
                    other => TaskType::Other(other.to_string()),
                };

                let task_order = current_plan.tasks.len() + 1;
                let mut task =
                    PlanTask::new(task_order, title.clone(), description, parsed_type.clone());
                task.complexity = complexity.clamp(1, 5);
                task.acceptance_criteria = acceptance_criteria;
                let earlier: Vec<_> = current_plan
                    .tasks
                    .iter()
                    .flat_map(|t| t.files.clone())
                    .collect();
                task.files = Validation {
                    root: &context.working_directory,
                    // The policy is checked when a file is written.
                    denied: &|_| None,
                    read: &Default::default(),
                    uncommitted: &Default::default(),
                }
                .check_task_files(&files, &earlier)
                .map_err(|errors| ToolError::InvalidInput(errors.join("\n")))?;

                // Validate and convert dependency order numbers to task IDs
                for dep_order in dependencies {
                    if dep_order == 0 {
                        return Err(ToolError::InvalidInput(
                            "Task numbers start at 1, not 0".to_string(),
                        ));
                    }
                    if dep_order >= task_order {
                        return Err(ToolError::InvalidInput(format!(
                            "Task {} cannot depend on task {} (not yet created or would create a cycle)",
                            task_order, dep_order
                        )));
                    }

                    let dep_task = current_plan.tasks.get(dep_order - 1).ok_or_else(|| {
                        ToolError::InvalidInput(format!(
                            "Invalid dependency: task {} does not exist",
                            dep_order
                        ))
                    })?;

                    task.dependencies.push(dep_task.id);
                }

                current_plan.add_task(task);

                format!(
                    "✓ Added task #{}: '{}'\n  Type: {:?} | Complexity: {}★\n  Total tasks: {}",
                    task_order,
                    title,
                    parsed_type,
                    complexity,
                    current_plan.tasks.len()
                )
            }

            PlanOperation::UpdatePlan {
                title,
                description,
                context: ctx,
                risks,
                test_strategy,
                technical_stack,
            } => {
                let current_plan = plan.as_mut().ok_or_else(|| {
                    ToolError::InvalidInput("No active plan to update.".to_string())
                })?;

                if let Some(t) = title {
                    current_plan.title = t;
                }
                if let Some(d) = description {
                    current_plan.description = d;
                }
                if let Some(c) = ctx {
                    current_plan.context = c;
                }
                if let Some(r) = risks {
                    current_plan.risks = r;
                }
                if let Some(ts) = test_strategy {
                    current_plan.test_strategy = ts;
                }
                if let Some(stack) = technical_stack {
                    current_plan.technical_stack = stack;
                }
                current_plan.updated_at = Utc::now();

                "✓ Plan updated successfully".to_string()
            }

            PlanOperation::Finalize => {
                tracing::info!("🔧 Finalize operation starting...");

                let current_plan = plan.as_mut().ok_or_else(|| {
                    tracing::error!("❌ Finalize failed: No active plan");
                    ToolError::InvalidInput("No active plan to finalize.".to_string())
                })?;

                if current_plan.tasks.is_empty() {
                    tracing::warn!("⚠️ Cannot finalize: Plan has no tasks");
                    return Ok(ToolResult::error(
                        "Cannot finalize plan with no tasks. Add tasks first.".to_string(),
                    ));
                }

                tracing::debug!(
                    "📋 Finalizing plan: title='{}', tasks={}, status={:?}",
                    current_plan.title,
                    current_plan.tasks.len(),
                    current_plan.status
                );

                // Validate dependencies before finalizing
                if let Err(e) = current_plan.validate_dependencies() {
                    tracing::error!("❌ Dependency validation failed: {}", e);
                    return Ok(ToolResult::error(format!(
                        "Cannot finalize plan: {}\n\n\
                         Please fix the dependency issues before finalizing.",
                        e
                    )));
                }

                // Get validation warnings
                let warnings = current_plan.get_validation_warnings();
                let warning_text = if !warnings.is_empty() {
                    let warning_list = warnings
                        .iter()
                        .map(|w| format!("  {}", w))
                        .collect::<Vec<_>>()
                        .join("\n");
                    format!("\n\n📊 Plan Quality Notes:\n{}\n", warning_list)
                } else {
                    String::new()
                };

                let unlisted = tasks_without_files(current_plan);
                let files_text = if unlisted.is_empty() {
                    String::new()
                } else {
                    format!(
                        "\n\n📄 These editing tasks list no `files`, so each of their writes \
                         will ask the user: {}\n",
                        unlisted.join(", ")
                    )
                };

                // Change status
                let old_status = current_plan.status.clone();
                current_plan.status = PlanStatus::PendingApproval;
                current_plan.updated_at = Utc::now();

                tracing::info!(
                    "✅ Plan status changed: {:?} → {:?}",
                    old_status,
                    current_plan.status
                );

                format!(
                    "✓ Plan finalized and ready for review!\n\n\
                     📋 Plan: {}\n\
                     📝 {} tasks ready for execution{}{}\n\
                     Press Ctrl+P to review the plan.",
                    current_plan.title,
                    current_plan.tasks.len(),
                    warning_text,
                    files_text
                )
            }

            PlanOperation::Status => {
                if let Some(current_plan) = &plan {
                    format!(
                        "📋 Current Plan Status\n\n\
                         Title: {}\n\
                         Status: {:?}\n\
                         Tasks: {}\n\
                         Created: {}\n\
                         Updated: {}",
                        current_plan.title,
                        current_plan.status,
                        current_plan.tasks.len(),
                        current_plan.created_at.format("%Y-%m-%d %H:%M:%S"),
                        current_plan.updated_at.format("%Y-%m-%d %H:%M:%S")
                    )
                } else {
                    "No active plan. Create one with 'create' operation.".to_string()
                }
            }

            PlanOperation::NextTask => {
                let current_plan = plan
                    .as_ref()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                if let Some(next_task) = current_plan.next_executable_task() {
                    format!(
                        "🎯 Next Task to Execute\n\n\
                         Task #{}: {}\n\
                         Type: {:?}\n\
                         Complexity: {}\n\
                         Description: {}\n\n\
                         Acceptance Criteria:\n{}\n\n\
                         Use 'start_task' with task_order={} to begin execution.",
                        next_task.order,
                        next_task.title,
                        next_task.task_type,
                        next_task.complexity_stars(),
                        next_task.description,
                        next_task
                            .acceptance_criteria
                            .iter()
                            .map(|c| format!("  • {}", c))
                            .collect::<Vec<_>>()
                            .join("\n"),
                        next_task.order
                    )
                } else {
                    let summary = current_plan.execution_summary();
                    if summary.pending == 0 && summary.in_progress == 0 {
                        "✅ All tasks completed! No more tasks to execute.".to_string()
                    } else if summary.in_progress > 0 {
                        format!(
                            "⏳ {} task(s) currently in progress. Complete them before starting new ones.",
                            summary.in_progress
                        )
                    } else {
                        "⚠️ No tasks ready. Check for blocked dependencies or failed tasks."
                            .to_string()
                    }
                }
            }

            PlanOperation::StartTask { task_order } => {
                let current_plan = plan
                    .as_mut()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                // Check if task exists and get its status
                let task_status = current_plan
                    .get_task_by_order(task_order)
                    .ok_or_else(|| {
                        ToolError::InvalidInput(format!("Task #{} not found.", task_order))
                    })?
                    .status
                    .clone();

                if !matches!(task_status, crate::plan::TaskStatus::Pending) {
                    return Ok(ToolResult::error(format!(
                        "Task #{} is not pending (current status: {:?})",
                        task_order, task_status
                    )));
                }

                // Check dependencies
                let deps_satisfied = current_plan
                    .get_task_by_order(task_order)
                    .map(|t| current_plan.dependencies_satisfied(t))
                    .unwrap_or(false);

                if !deps_satisfied {
                    return Ok(ToolResult::error(format!(
                        "Cannot start task #{}: dependencies not satisfied.",
                        task_order
                    )));
                }

                // Now get mutable reference and update
                let task = current_plan.get_task_by_order_mut(task_order).unwrap();
                task.start_execution();
                let task_title = task.title.clone();
                // Surface the acceptance criteria at the moment work begins -
                // they are the definition of done, and a model that never sees
                // them again after add_task cannot work toward them.
                let criteria_section = if task.acceptance_criteria.is_empty() {
                    String::new()
                } else {
                    format!(
                        "\n\nAcceptance criteria - the task is done when:\n{}",
                        task.acceptance_criteria
                            .iter()
                            .map(|c| format!("  - {c}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    )
                };

                current_plan.status = PlanStatus::InProgress;

                format!(
                    "▶️ Started Task #{}: {}{}\n\n\
                     Now execute the task by:\n\
                     1. Using appropriate tools (read_file, write_file, bash, etc.)\n\
                     2. Recording tool calls with 'record_tool_call'\n\
                     3. Completing with 'complete_task' when done\n\
                     4. Reflecting on results with 'reflect'",
                    task_order, task_title, criteria_section
                )
            }

            PlanOperation::CompleteTask {
                task_order,
                success,
                output,
                artifacts,
            } => {
                let current_plan = plan
                    .as_mut()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                let task = current_plan
                    .get_task_by_order_mut(task_order)
                    .ok_or_else(|| {
                        ToolError::InvalidInput(format!("Task #{} not found.", task_order))
                    })?;

                for artifact in artifacts {
                    task.add_artifact(artifact);
                }

                // Captured before complete_execution mutates the task: on a
                // successful completion the criteria are echoed back as the
                // checklist this completion claims to satisfy - and their
                // absence is called out, since a completion with no criteria
                // is unverified beyond the observed-work evidence gate.
                let acceptance_criteria = task.acceptance_criteria.clone();

                task.complete_execution(output.clone(), success);

                let status_msg = if success {
                    let criteria_section = if acceptance_criteria.is_empty() {
                        "\n\n⚠️ This task defined no acceptance_criteria, so this completion \
                         cannot be checked against a definition of done. For future plans, \
                         set acceptance_criteria in add_task."
                            .to_string()
                    } else {
                        format!(
                            "\n\nAcceptance criteria this completion claims to satisfy - \
                             verify each one:\n{}",
                            acceptance_criteria
                                .iter()
                                .map(|c| format!("  - {c}"))
                                .collect::<Vec<_>>()
                                .join("\n")
                        )
                    };
                    format!(
                        "✅ Task #{} completed successfully!\n\nOutput: {}{}\n\n\
                         Next: Use 'reflect' to analyze the results, then 'next_task' to continue.",
                        task_order, output, criteria_section
                    )
                } else {
                    let can_retry = task.can_retry();
                    format!(
                        "❌ Task #{} failed (attempt {}/{})\n\nOutput: {}\n\n{}",
                        task_order,
                        task.retry_count,
                        task.max_retries,
                        output,
                        if can_retry {
                            "Next: Use 'reflect' to analyze what went wrong, then retry if appropriate."
                        } else {
                            "Max retries reached. Use 'reflect' to document the failure."
                        }
                    )
                };

                // Check if all tasks are complete
                if current_plan.is_complete() {
                    current_plan.complete();
                }

                status_msg
            }

            PlanOperation::Reflect {
                task_order,
                reflection,
                should_retry,
                adjustment_needed,
            } => {
                let current_plan = plan
                    .as_mut()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                let task = current_plan
                    .get_task_by_order_mut(task_order)
                    .ok_or_else(|| {
                        ToolError::InvalidInput(format!("Task #{} not found.", task_order))
                    })?;

                task.add_reflection(reflection.clone());

                let mut response = format!(
                    "🤔 Reflection recorded for Task #{}:\n\n{}\n\n",
                    task_order, reflection
                );

                if should_retry && task.can_retry() {
                    // Reset to pending for retry
                    task.status = crate::plan::TaskStatus::Pending;
                    response.push_str("🔄 Task marked for retry. Use 'start_task' to retry.\n");
                }

                if let Some(adjustment) = adjustment_needed {
                    response.push_str(&format!(
                        "⚙️ Plan adjustment needed: {}\n\
                         Consider using 'add_task' to add corrective tasks or 'update_plan' to revise the plan.",
                        adjustment
                    ));
                }

                response
            }

            PlanOperation::RecordToolCall {
                task_order,
                tool_name,
                input,
                output,
                success,
            } => {
                let current_plan = plan
                    .as_mut()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                let task = current_plan
                    .get_task_by_order_mut(task_order)
                    .ok_or_else(|| {
                        ToolError::InvalidInput(format!("Task #{} not found.", task_order))
                    })?;

                let tool_call = PlanToolCall {
                    tool_name: tool_name.clone(),
                    input,
                    output: output.clone(),
                    success,
                    timestamp: Utc::now(),
                };

                task.record_tool_call(tool_call);

                format!(
                    "📝 Recorded tool call: {} ({})",
                    tool_name,
                    if success { "success" } else { "failed" }
                )
            }

            PlanOperation::SkipTask { task_order, reason } => {
                let current_plan = plan
                    .as_mut()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                let task = current_plan
                    .get_task_by_order_mut(task_order)
                    .ok_or_else(|| {
                        ToolError::InvalidInput(format!("Task #{} not found.", task_order))
                    })?;

                task.skip(Some(reason.clone()));

                format!(
                    "⏭️ Skipped Task #{}: {}\nReason: {}",
                    task_order, task.title, reason
                )
            }

            PlanOperation::Summary => {
                let current_plan = plan
                    .as_ref()
                    .ok_or_else(|| ToolError::InvalidInput("No active plan.".to_string()))?;

                let summary = current_plan.execution_summary();

                format!(
                    "📊 Execution Summary\n\n\
                     Plan: {}\n\
                     Status: {:?}\n\n\
                     Tasks: {} total\n\
                     ✅ Completed: {}\n\
                     ❌ Failed: {}\n\
                     ▶️ In Progress: {}\n\
                     ⏸️ Pending: {}\n\
                     ⏭️ Skipped: {}\n\
                     🚫 Blocked: {}\n\n\
                     Progress: {:.1}%\n\
                     Success Rate: {:.1}%\n\
                     Total Retries: {}\n\
                     Total Tool Calls: {}",
                    current_plan.title,
                    current_plan.status,
                    summary.total_tasks,
                    summary.completed,
                    summary.failed,
                    summary.in_progress,
                    summary.pending,
                    summary.skipped,
                    summary.blocked,
                    current_plan.progress_percentage(),
                    summary.success_rate,
                    summary.total_retries,
                    summary.total_tool_calls
                )
            }
        };

        // Save plan to file with atomic write
        if let Some(ref current_plan) = plan {
            let json = serde_json::to_string_pretty(current_plan)
                .map_err(|e| ToolError::InvalidInput(format!("Failed to serialize plan: {}", e)))?;

            // Atomic write: write to temp file, then rename
            let temp_file = plan_file.with_extension("tmp");

            // Write to temp file
            tokio::fs::write(&temp_file, &json)
                .await
                .map_err(ToolError::Io)?;

            // Atomic rename (ensures consistency even if interrupted)
            tokio::fs::rename(&temp_file, &plan_file)
                .await
                .map_err(ToolError::Io)?;

            tracing::info!(
                "💾 Plan saved to file: {} (status: {:?})",
                plan_file.display(),
                current_plan.status
            );

            // Verify file was written correctly
            if plan_file.exists() {
                match tokio::fs::read_to_string(&plan_file).await {
                    Ok(content) => match serde_json::from_str::<PlanDocument>(&content) {
                        Ok(saved_plan) => {
                            tracing::debug!(
                                "✅ Verified saved plan: status={:?}, tasks={}",
                                saved_plan.status,
                                saved_plan.tasks.len()
                            );

                            if saved_plan.status != current_plan.status {
                                tracing::error!(
                                    "❌ Status mismatch! Expected {:?}, got {:?}",
                                    current_plan.status,
                                    saved_plan.status
                                );
                            }
                        }
                        Err(e) => {
                            tracing::error!("❌ Failed to parse saved plan: {}", e);
                        }
                    },
                    Err(e) => {
                        tracing::error!("❌ Failed to read saved plan: {}", e);
                    }
                }
            } else {
                tracing::error!("❌ Plan file does not exist after save!");
            }
        }

        Ok(ToolResult::success(result))
    }
}

#[cfg(test)]
#[path = "plan_tool_security_tests.rs"]
mod plan_tool_security_tests;

#[cfg(test)]
mod leniency_tests {
    use super::*;
    use tempfile::TempDir;

    /// Regression: `create` required `description` and `add_task` required
    /// `description` + `task_type`. A local model (gemma4) omitted them,
    /// got "missing field" serde errors, and its corrected retries shared a
    /// loop signature (same title) - the loop breaker killed the plan after
    /// one task. Title-only calls must now pass validation.
    #[test]
    fn title_only_create_and_add_task_are_valid() {
        let tool = PlanTool;
        assert!(tool
            .validate_input(&serde_json::json!({
                "operation": "create",
                "title": "Implement platformer game"
            }))
            .is_ok());
        assert!(tool
            .validate_input(&serde_json::json!({
                "operation": "add_task",
                "title": "Implement Player Class and Physics"
            }))
            .is_ok());
    }

    /// Acceptance criteria must round-trip through the execution flow: shown
    /// at start_task (the definition of done, visible when work begins) and
    /// echoed at complete_task as the checklist the completion claims to
    /// satisfy. Previously they were write-only - accepted at add_task and
    /// never surfaced again, so models had no reason to set or honor them.
    #[tokio::test]
    async fn acceptance_criteria_are_surfaced_at_start_and_completion() {
        let temp_dir = TempDir::new().unwrap();
        let context = ToolExecutionContext::new(uuid::Uuid::new_v4())
            .with_working_directory(temp_dir.path().to_path_buf());
        let tool = PlanTool;

        tool.execute(
            serde_json::json!({ "operation": "create", "title": "Game" }),
            &context,
        )
        .await
        .unwrap();
        tool.execute(
            serde_json::json!({
                "operation": "add_task",
                "title": "Player physics",
                "acceptance_criteria": ["player.py exists", "gravity pulls the player down"]
            }),
            &context,
        )
        .await
        .unwrap();

        let started = tool
            .execute(
                serde_json::json!({ "operation": "start_task", "task_order": 1 }),
                &context,
            )
            .await
            .unwrap();
        assert!(
            started.output.contains("gravity pulls the player down"),
            "start_task must show the criteria, got: {}",
            started.output
        );

        let completed = tool
            .execute(
                serde_json::json!({
                    "operation": "complete_task", "task_order": 1,
                    "success": true, "output": "done"
                }),
                &context,
            )
            .await
            .unwrap();
        assert!(
            completed.output.contains("player.py exists"),
            "complete_task must echo the criteria to verify, got: {}",
            completed.output
        );
        assert!(
            !completed.output.contains("no acceptance_criteria"),
            "a task WITH criteria must not get the missing-criteria warning"
        );
    }

    /// Completing a task that never defined acceptance criteria must say so -
    /// the completion is unverified beyond the observed-work evidence gate.
    #[tokio::test]
    async fn completing_without_criteria_warns() {
        let temp_dir = TempDir::new().unwrap();
        let context = ToolExecutionContext::new(uuid::Uuid::new_v4())
            .with_working_directory(temp_dir.path().to_path_buf());
        let tool = PlanTool;

        tool.execute(
            serde_json::json!({ "operation": "create", "title": "Game" }),
            &context,
        )
        .await
        .unwrap();
        tool.execute(
            serde_json::json!({ "operation": "add_task", "title": "Polish" }),
            &context,
        )
        .await
        .unwrap();
        tool.execute(
            serde_json::json!({ "operation": "start_task", "task_order": 1 }),
            &context,
        )
        .await
        .unwrap();

        let completed = tool
            .execute(
                serde_json::json!({
                    "operation": "complete_task", "task_order": 1,
                    "success": true, "output": "done"
                }),
                &context,
            )
            .await
            .unwrap();
        assert!(
            completed.output.contains("no acceptance_criteria"),
            "missing criteria must be called out, got: {}",
            completed.output
        );
    }

    /// The sparse calls must also execute end-to-end: create a plan and add
    /// a task with nothing but titles, defaults filling in the rest.
    #[tokio::test]
    async fn sparse_plan_calls_execute_end_to_end() {
        let temp_dir = TempDir::new().unwrap();
        let context = ToolExecutionContext::new(uuid::Uuid::new_v4())
            .with_working_directory(temp_dir.path().to_path_buf());
        let tool = PlanTool;

        let created = tool
            .execute(
                serde_json::json!({ "operation": "create", "title": "Platformer" }),
                &context,
            )
            .await
            .unwrap();
        assert!(created.success, "title-only create must succeed");

        let added = tool
            .execute(
                serde_json::json!({ "operation": "add_task", "title": "Player physics" }),
                &context,
            )
            .await
            .unwrap();
        assert!(added.success, "title-only add_task must succeed");
        assert!(
            added.output.contains("Player physics"),
            "the task must actually be added, got: {}",
            added.output
        );
    }
}
