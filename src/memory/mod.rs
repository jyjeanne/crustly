//! Long-term memory: durable facts and preferences kept in the Crustly
//! database and recalled into later requests (docs/improve-memory.md).
//!
//! [`MemoryStore`] is the public API. Every write goes through
//! [`MemoryStore::save`], which applies the rules of section 8. Every request
//! reads through [`MemoryStore::recall`], which applies section 9. Errors
//! inside the store are returned as `Result`; callers on the request path log
//! them and carry on, so memory never fails a request.

pub mod anchors;
pub mod code_knowledge;
pub mod consolidate;
pub mod embed;
pub mod extract;
pub mod extraction;
pub mod model;
pub mod paths;
pub mod project;
pub mod recall;
pub mod secret_scan;
pub mod semantic;
pub mod transfer;
pub mod vector;
pub mod vector_index;

use crate::config::MemoryConfig;
use crate::db::repository::memory::InsertMemory;
use crate::db::repository::MemoryRepository;
use anyhow::Result;
use chrono::{DateTime, Utc};
use model::{
    content_hash, normalize, validate, Memory, MemoryCategory, MemoryScope, MemorySource,
    MemoryStatus, NewMemory, ProjectId, RejectReason, SaveOutcome,
};
use project::ProjectIdentity;
use recall::Ranked;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

/// Importance used when a save gives none, or an out-of-range one.
const DEFAULT_IMPORTANCE: u8 = 3;

/// Recent-work lines recalled on a session's first request, and their cap.
const RECENT_WORK_ENTRIES: usize = 3;
const RECENT_WORK_MAX_TOKENS: u32 = 150;

/// Upper bound on keyword matches read per request.
const KEYWORD_LIMIT: i64 = 1_000;

/// What recall returned for one request, for tests and diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct RecallRequest<'a> {
    pub project: &'a ProjectIdentity,
    pub message: &'a str,
    /// The message before this one, used for short follow-up requests.
    pub previous: Option<&'a str>,
    /// Context window of the model that will receive the block, in tokens.
    pub window: u32,
    /// True for a session's first request, which also gets recent work.
    pub first_request: bool,
    /// Project root, where the progress log is read from.
    pub root: &'a Path,
}

/// Which memories a search covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchScope {
    All,
    Global,
    Project,
}

/// How the notice of a save starts.
const SAVED: &str = "Remembered (";

/// Whether a notice only announces a save. The others name a command for the
/// user to run, so they must be readable in full.
pub fn announces_a_save(notice: &str) -> bool {
    notice.starts_with(SAVED)
}

/// A project whose folder is gone, and that the current one may continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedProject {
    pub id: ProjectId,
    pub root: String,
    /// Active memories waiting under the old path.
    pub memories: i64,
}

impl MovedProject {
    /// What to tell the user, with the command that moves the memories.
    pub fn suggestion(&self) -> String {
        format!(
            "{} under {}, which is gone and has the same git remote. \
             If you moved this project: crustly memory relink-project {}",
            match self.memories {
                1 => "1 memory is".to_string(),
                n => format!("{n} memories are"),
            },
            self.root,
            self.id.get(..8).unwrap_or(&self.id)
        )
    }
}

/// Public entry point for long-term memory.
pub struct MemoryStore {
    repo: MemoryRepository,
    config: MemoryConfig,
    /// Notices about saves, drained by [`MemoryStore::take_notices`].
    notices: semantic::Notices,
    /// Semantic search, when an embedder is configured (see `with_embedder`).
    embed: Option<semantic::EmbedHandle>,
    /// Bumped on every change to memories or vectors; cached indexes older
    /// than this are rebuilt.
    generation: Arc<std::sync::atomic::AtomicU64>,
    index_cache: std::sync::Mutex<Option<semantic::CachedIndex>>,
    /// Set once a failed query embedding has been logged, so it is not repeated.
    query_warned: std::sync::atomic::AtomicBool,
    /// Set once a moved project was looked for, so it is suggested once.
    relink_checked: std::sync::atomic::AtomicBool,
    /// Extraction from conversations, when `[memory.extraction]` enables it.
    extraction: Option<extraction::ExtractionHandle>,
    /// Sessions with an extraction run in progress.
    running: Mutex<std::collections::HashSet<Uuid>>,
    /// (session, memory) pairs already shown through a tool result.
    shown: Mutex<std::collections::HashSet<(Uuid, Uuid)>>,
    /// Code knowledge from an okf-rs bundle (§23), when detected.
    code: Option<Arc<code_knowledge::CodeKnowledge>>,
    /// Why code knowledge is off, for `crustly memory status`.
    code_off: Option<String>,
}

impl MemoryStore {
    pub fn new(pool: SqlitePool, config: MemoryConfig) -> Self {
        Self {
            repo: MemoryRepository::new(pool),
            config: config.sanitized(),
            notices: semantic::Notices::default(),
            embed: None,
            generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            index_cache: std::sync::Mutex::new(None),
            query_warned: std::sync::atomic::AtomicBool::new(false),
            relink_checked: std::sync::atomic::AtomicBool::new(false),
            extraction: None,
            running: Mutex::new(std::collections::HashSet::new()),
            shown: Mutex::new(std::collections::HashSet::new()),
            code: None,
            code_off: None,
        }
    }

    /// A store on the same database, as a new session opens it.
    #[cfg(test)]
    pub(crate) fn reopened(&self) -> Self {
        Self::new(self.repo.pool(), self.config.clone())
    }

    /// Turn on semantic recall with `embedder`, and start the background
    /// worker that embeds memories as they are saved. Needs a running Tokio
    /// runtime, since the worker is spawned here.
    pub fn with_embedder(
        self,
        embedder: Arc<dyn embed::Embedder>,
        runtime: semantic::EmbedRuntime,
    ) -> Self {
        self.attach_embedder(embedder, runtime, true)
    }

    /// Attach an embedder. With `background` false no worker is started, so
    /// queued saves are not embedded; one-shot commands use this, and embed
    /// through `reindex` only when asked.
    pub fn attach_embedder(
        mut self,
        embedder: Arc<dyn embed::Embedder>,
        runtime: semantic::EmbedRuntime,
        background: bool,
    ) -> Self {
        let (queue_tx, queue_rx) = semantic::queue();
        if background {
            semantic::spawn_worker(
                MemoryRepository::new(self.repo.pool()),
                embedder.clone(),
                runtime.clone(),
                self.generation.clone(),
                self.notices.clone(),
                queue_rx,
            );
        }
        self.embed = Some(semantic::EmbedHandle {
            embedder,
            queue: queue_tx,
            runtime,
        });
        self
    }

    /// Mark cached indexes stale after a change to memories or vectors.
    fn changed(&self) {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// Queue a memory for embedding, when semantic search is on. A full queue
    /// drops the id; the backfill at the next start embeds it.
    fn queue_embedding(&self, id: Uuid) {
        if let Some(handle) = &self.embed {
            let _ = handle.queue.try_send(id);
        }
    }

    /// Embed every memory that lacks a vector, and optionally delete vectors
    /// of other models. Returns (embedded, pruned). Errors if no embedder is
    /// configured or the server cannot be reached.
    pub async fn reindex(&self, prune: bool) -> Result<(usize, u64)> {
        let Some(handle) = self.embed.as_ref() else {
            anyhow::bail!("no embedding model is configured ([memory.embeddings] provider)");
        };
        let embedded = semantic::backfill(
            &self.repo,
            handle.embedder.as_ref(),
            &handle.runtime,
            &self.generation,
            &self.notices,
        )
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        let pruned = if prune {
            let n = self
                .repo
                .prune_embeddings_except(handle.embedder.model_id())
                .await?;
            self.changed();
            n
        } else {
            0
        };
        Ok((embedded, pruned))
    }

    /// Embedding status for `memory status`: (model, memories with a vector,
    /// active memories). `None` when no embedder is configured.
    pub async fn embedding_status(&self) -> Result<Option<(String, i64, i64)>> {
        let Some(handle) = self.embed.as_ref() else {
            return Ok(None);
        };
        let (indexed, active) = self
            .repo
            .embedding_counts(handle.embedder.model_id())
            .await?;
        Ok(Some((
            handle.embedder.model_id().to_string(),
            indexed,
            active,
        )))
    }

    /// Record the project before its memories are used.
    pub async fn register_project(&self, project: &ProjectIdentity) -> Result<()> {
        self.repo.upsert_project(project, Utc::now()).await?;
        if !self
            .relink_checked
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            if let Err(err) = self.suggest_relink(project).await {
                tracing::warn!("moved projects not checked: {err:#}");
            }
        }
        Ok(())
    }

    /// Tell the user when this project looks like one they moved. Only while
    /// it has no memory of its own; `memory status` says it at any time.
    async fn suggest_relink(&self, project: &ProjectIdentity) -> Result<()> {
        let moved = self.moved_projects(project).await?;
        if moved.is_empty() || self.repo.has_memories(&project.id).await? {
            return Ok(());
        }
        for old in &moved {
            self.push_notice(old.suggestion());
        }
        Ok(())
    }

    /// Projects whose folder is gone and whose git remote is this project's:
    /// probably this one before it was moved or cloned again. Nothing is
    /// relinked without the user, since the remote does not prove it.
    pub async fn moved_projects(&self, project: &ProjectIdentity) -> Result<Vec<MovedProject>> {
        let Some(remote) = project.remote_url.as_deref() else {
            return Ok(Vec::new());
        };
        let others = self.repo.other_projects_with_remote(&project.id).await?;
        Ok(others
            .into_iter()
            .filter(|(_, root, url, _)| {
                // A folder that cannot be checked is not reported as gone.
                project::same_remote(remote, url)
                    && matches!(std::path::Path::new(root).try_exists(), Ok(false))
            })
            .map(|(id, root, _, memories)| MovedProject { id, root, memories })
            .collect())
    }

    /// Save a memory, applying section 8: normalise, validate, scan for
    /// secrets, reinforce or touch an exact duplicate, check any replacement,
    /// then insert. Rejections are returned, not raised, so the caller can
    /// show the reason to the user or the model.
    pub async fn save(&self, new: NewMemory) -> Result<SaveOutcome> {
        self.save_with(new, MemoryStatus::Active, false).await
    }

    /// The save rules of section 8, with the status and evidence the caller
    /// has. `pending` holds the memory for review: it is not recalled, and its
    /// `replaces` target, checked by the same rules, is superseded only when
    /// the user approves it. `user_evidence` means the user said it, so it may
    /// reinforce a repeat, approve a pending repeat, and replace a memory the
    /// user saved.
    async fn save_with(
        &self,
        new: NewMemory,
        status: MemoryStatus,
        user_evidence: bool,
    ) -> Result<SaveOutcome> {
        let now = Utc::now();
        if let Err(reason) = validate(&new.content) {
            return Ok(SaveOutcome::Rejected(reason));
        }
        let content = normalize(&new.content);
        if let Some(rule) = secret_scan::scan(&content) {
            return Ok(SaveOutcome::Rejected(RejectReason::Secret { rule }));
        }

        let actor = actor_for(new.source);
        let hash = content_hash(&content);
        let existing = self.repo.find_by_hash(&new.scope, &hash).await?;
        // A conversation that only mentions a fact the user has corrected must
        // not bring it back: the extractor's copy waits for review, and its
        // repeats do not approve it. A stated change of mind, which replaces
        // the current memory on the user's word, goes through.
        let held = new.source == MemorySource::Extracted
            && new.category != MemoryCategory::Episode
            && status == MemoryStatus::Active
            && !(user_evidence && new.replaces.is_some())
            && existing
                .as_ref()
                .is_none_or(|e| e.status == MemoryStatus::Pending)
            && self.repo.was_replaced(&new.scope, &hash).await?;
        let status = if held { MemoryStatus::Pending } else { status };
        if let Some(existing) = existing {
            let user_said_it = new.source == MemorySource::User || user_evidence;
            if user_said_it {
                self.repo.reinforce(existing.id, actor, now).await?;
            } else {
                // A repeat by the model is not evidence of importance (§8 step 4).
                self.repo.touch(existing.id, now).await?;
            }
            // A pending memory the user now says themselves is reviewed: it is
            // approved, and recalled from now on.
            let mut existing_active = existing.status == MemoryStatus::Active;
            if existing.status == MemoryStatus::Pending
                && status == MemoryStatus::Active
                && user_said_it
            {
                existing_active = self.approve(existing.id).await?.is_ok();
            } else if existing.status == MemoryStatus::Pending
                && new.source != MemorySource::Extracted
                && !self.config.extraction.review
                && self.repo.pending_replaces(existing.id).await?.is_none()
            {
                // Held only because it restates a replaced fact. Saving it on
                // purpose, by the model's tool or an import, would have created
                // it active, so it does not stay hidden behind a "duplicate".
                self.repo.approve(existing.id, actor, now).await?;
                self.changed();
                self.queue_embedding(existing.id);
                self.notify(
                    &new.scope,
                    existing.category.as_str(),
                    existing.id,
                    &content,
                );
                existing_active = true;
            }
            // The text is already remembered, but a `replaces` target is still
            // superseded by it, as long as the same rules allow the replacement
            // and the remembered copy is active.
            if let Some(old_id) = new.replaces.filter(|old| *old != existing.id) {
                if status == MemoryStatus::Active && existing_active {
                    if let Some(old) = self.repo.get(old_id).await? {
                        let allowed = old.status == MemoryStatus::Active
                            && old.scope == new.scope
                            && !(old.source == MemorySource::User
                                && new.source != MemorySource::User
                                && !user_evidence);
                        if allowed {
                            self.repo.supersede(old.id, existing.id, actor, now).await?;
                            self.changed();
                        }
                    }
                }
            }
            return Ok(SaveOutcome::Duplicate(existing.id));
        }

        let replaced = match new.replaces {
            Some(old_id) => match self.repo.get(old_id).await? {
                Some(old) if old.status != MemoryStatus::Active => {
                    return Ok(SaveOutcome::Rejected(RejectReason::NotFound))
                }
                Some(old) if old.scope != new.scope => {
                    return Ok(SaveOutcome::Rejected(RejectReason::ScopeMismatch))
                }
                Some(old)
                    if old.source == MemorySource::User
                        && new.source != MemorySource::User
                        && !user_evidence =>
                {
                    return Ok(SaveOutcome::Rejected(RejectReason::SavedByUser))
                }
                Some(old) => Some(old),
                None => return Ok(SaveOutcome::Rejected(RejectReason::NotFound)),
            },
            None => None,
        };

        let id = Uuid::new_v4();
        let importance = if (1..=5).contains(&new.importance) {
            new.importance
        } else {
            DEFAULT_IMPORTANCE
        };
        self.repo
            .insert(
                &InsertMemory {
                    id,
                    scope: new.scope.clone(),
                    category: new.category,
                    content: content.clone(),
                    content_hash: hash,
                    source: new.source,
                    importance,
                    status,
                    session_id: new.session_id,
                    expires_at: new.expires_at,
                    now,
                },
                actor,
            )
            .await?;
        if let Some(old) = replaced {
            if status == MemoryStatus::Active {
                self.repo.supersede(old.id, id, actor, now).await?;
            } else {
                // Held until the user approves this memory (§12.4).
                self.repo.set_pending_replaces(id, old.id).await?;
            }
        }
        self.changed();
        if status == MemoryStatus::Active {
            // A pending memory is embedded when it is approved.
            self.queue_embedding(id);
            self.notify(&new.scope, new.category.as_str(), id, &content);
        } else if held {
            self.push_notice(format!(
                "Not remembered yet, since it was replaced before: {content} [m:{}] (crustly memory review)",
                &id.simple().to_string()[..8]
            ));
        }
        // Code anchors (§23.3): a memory naming a function or a type is tied
        // to it. A failure only means no anchor; the memory is saved.
        if matches!(new.scope, MemoryScope::Project(_)) {
            if let Err(err) = self.anchor_automatically(id).await {
                tracing::warn!("could not anchor memory {id}: {err:#}");
            }
        }
        Ok(SaveOutcome::Created(id))
    }

    /// The memory block for one request, or `None` when nothing is recalled.
    /// Memory failures are logged and return `None`: they never fail a request.
    pub async fn recall(&self, request: &RecallRequest<'_>) -> Option<String> {
        match self.try_recall(request).await {
            Ok(block) => block,
            Err(err) => {
                tracing::warn!("memory recall skipped: {err:#}");
                None
            }
        }
    }

    /// Semantic scores for a request. `None` when semantic search is off, when
    /// the index is empty, or when the query embedding fails or is too slow:
    /// keyword recall then carries on alone.
    async fn semantic_scores(
        &self,
        project: &ProjectId,
        message: &str,
        now: DateTime<Utc>,
    ) -> Option<semantic::SemanticHits> {
        let handle = self.embed.as_ref()?;
        let runtime = &handle.runtime;
        let index = match semantic::current_index(
            &self.index_cache,
            &self.generation,
            &self.repo,
            project,
            handle.embedder.model_id(),
            now,
        )
        .await
        {
            Ok(index) => index,
            Err(err) => {
                tracing::warn!("memory index unavailable: {err:#}");
                return None;
            }
        };
        if index.is_empty() {
            return None;
        }
        let query = match tokio::time::timeout(
            runtime.query_timeout,
            handle
                .embedder
                .embed(embed::EmbedPurpose::Query, &[message.to_string()]),
        )
        .await
        {
            Ok(Ok(mut vectors)) if !vectors.is_empty() => vectors.remove(0),
            Ok(Err(err)) => {
                self.warn_query_once(&err.to_string());
                return None;
            }
            Err(_) => {
                self.warn_query_once("the query took too long");
                return None;
            }
            Ok(_) => return None,
        };
        let min = runtime.min_similarity;
        let scores = index
            .search(&query, semantic::SEMANTIC_CANDIDATES, min)
            .into_iter()
            .map(|(id, cosine)| (id, semantic::normalise(cosine, min)))
            .collect();
        Some(semantic::SemanticHits { scores, index })
    }

    /// Log a failed query embedding once per session, not on every request.
    fn warn_query_once(&self, reason: &str) {
        if !self
            .query_warned
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            tracing::warn!("semantic recall is off for this request: {reason}");
        }
    }

    async fn try_recall(&self, request: &RecallRequest<'_>) -> Result<Option<String>> {
        let now = Utc::now();
        let project_id: ProjectId = request.project.id.clone();
        let budget = self.config.recall_max_tokens.min(request.window / 16);

        let candidates = self.repo.candidates(&project_id, now).await?;
        if candidates.is_empty() {
            // Nothing to rank, but a session's first request still gets the
            // project's recent work from the progress log (§9.3).
            let (recent, _) = self.recent_work(request, &project_id, budget, now).await;
            return Ok(recall::render_block(&[], &recent));
        }

        // Keyword scores, when the message has searchable words.
        let keyword_hits: Vec<(Memory, f64)> =
            match recall::fts_match_expr(request.message, request.previous) {
                Some(expr) => {
                    self.repo
                        .fts_search(&expr, &project_id, now, KEYWORD_LIMIT)
                        .await?
                }
                None => Vec::new(),
            };
        // Semantic scores, when an embedder is configured and answers in time.
        // Without them, recall is keyword-only, as in Phase 1.
        let semantic = self
            .semantic_scores(&project_id, request.message, now)
            .await;
        let (similarities, index) = match &semantic {
            Some(hits) => (hits.scores.clone(), Some(hits.index.clone())),
            None => (HashMap::new(), None),
        };
        // Memories about a path the message mentions count as a keyword match
        // at the best score (K = 1 in section 13.5), so they pass the floor.
        // An absolute path in the message is matched in its project-relative
        // form too, as globs are written.
        let root = &request.project.root;
        let mentioned: Vec<String> = paths::mentioned_paths(request.message)
            .into_iter()
            .flat_map(|m| {
                let relative = paths::project_relative(&m, root, root).filter(|r| *r != m);
                std::iter::once(m).chain(relative)
            })
            .collect();
        let mut path_hits: std::collections::HashSet<Uuid> = std::collections::HashSet::new();
        if !mentioned.is_empty() {
            for (id, glob) in self.repo.path_globs_for(&project_id, now).await? {
                if mentioned
                    .iter()
                    .any(|m| paths::matches(std::slice::from_ref(&glob), m))
                {
                    path_hits.insert(id);
                }
            }
        }
        let best_keyword = keyword_hits
            .iter()
            .map(|(_, bm25)| *bm25)
            .fold(f64::INFINITY, f64::min);
        let best_keyword = if best_keyword.is_finite() {
            best_keyword
        } else {
            -1.0
        };

        // When semantic search answered, every relevant candidate is scored
        // with the same weights. A keyword hit it did not return scores 0 on
        // similarity; without that, the keyword-only weighting (meant for
        // when semantic search is off) would put a weak keyword match above a
        // clear semantic one. A path match counts as the best match on both.
        let semantic_on = semantic.is_some();
        // Code knowledge (§23.3): a memory anchored to a concept the message
        // names counts like a path match (K = 1); one anchored to a direct
        // caller or callee of such a concept counts as half a match.
        let anchor = self.anchor_hits(&project_id, request.message).await;
        let ranked: Vec<Ranked> = candidates
            .into_iter()
            .map(|memory| {
                let path_hit = path_hits.contains(&memory.id) || anchor.direct.contains(&memory.id);
                let near_hit = !path_hit && anchor.neighbours.contains(&memory.id);
                // bm25 is negative, best most negative: half of it is K = 0.5.
                let half = best_keyword * 0.5;
                let keyword = keyword_hits
                    .iter()
                    .find(|(hit, _)| hit.id == memory.id)
                    .map(|(_, bm25)| *bm25)
                    .or_else(|| path_hit.then_some(best_keyword))
                    .map(|k| if near_hit { k.min(half) } else { k })
                    .or_else(|| near_hit.then_some(half));
                let similarity = match similarities.get(&memory.id).copied() {
                    _ if semantic_on && path_hit => Some(1.0),
                    Some(s) if near_hit => Some(s.max(0.5)),
                    None if semantic_on && near_hit => Some(0.5),
                    Some(s) => Some(s),
                    None if semantic_on && keyword.is_some() => Some(0.0),
                    None => None,
                };
                Ranked {
                    memory,
                    keyword,
                    similarity,
                }
            })
            .collect();

        let (recent, recent_ids) = self.recent_work(request, &project_id, budget, now).await;
        // Recent work is taken from the budget (§9.3), and an episode shown
        // there is not listed a second time among the project's memories.
        let recent_tokens: u32 = recent
            .iter()
            .map(|line| crate::llm::agent::context::token_count(line))
            .sum();
        let ranked: Vec<Ranked> = ranked
            .into_iter()
            .filter(|r| !recent_ids.contains(&r.memory.id))
            .collect();

        // The search already applied the similarity threshold, so the floor
        // here is zero: any memory with a score is relevant.
        let mut selected = recall::select(
            &ranked,
            budget.saturating_sub(recent_tokens),
            self.config.pinned_min_importance,
            now,
            0.0,
        );
        if let Some(index) = &index {
            selected = semantic::drop_near_duplicates(selected, index);
        }
        if !selected.is_empty() {
            let ids: Vec<Uuid> = selected.iter().map(|m| m.id).collect();
            if let Err(err) = self.repo.record_recall(&ids, now).await {
                tracing::warn!("could not record recall: {err:#}");
            }
        }
        // An anchored memory shows where its code is now (§23.3).
        let locations = self.anchor_locations(&project_id, &selected).await;
        Ok(recall::render_block_located(&selected, &recent, &locations))
    }

    /// The "Recent work" lines for a session's first request, at most
    /// `RECENT_WORK_MAX_TOKENS` (and never more than the budget), with the ids
    /// of the episodes they come from. Episodes, written at session end,
    /// describe the work better than the progress log; the log is the
    /// fallback before any exist. The newest entries are kept first.
    async fn recent_work(
        &self,
        request: &RecallRequest<'_>,
        project_id: &ProjectId,
        budget: u32,
        now: DateTime<Utc>,
    ) -> (Vec<String>, Vec<Uuid>) {
        if !(request.first_request && self.config.recent_work) {
            return (Vec::new(), Vec::new());
        }
        let cap = RECENT_WORK_MAX_TOKENS.min(budget);
        let episodes = self
            .repo
            .episodes_for(project_id, now, RECENT_WORK_ENTRIES as i64)
            .await
            .unwrap_or_default();
        if episodes.is_empty() {
            let lines = crate::llm::agent::project_memory::recent_work(
                request.root,
                RECENT_WORK_ENTRIES,
                cap,
            );
            return (lines, Vec::new());
        }
        let mut lines = Vec::new();
        let mut ids = Vec::new();
        let mut used = 0u32;
        // `episodes_for` lists them oldest first.
        for memory in episodes.iter().rev() {
            let line = format!(
                "{}: {}",
                memory.created_at.format("%Y-%m-%d"),
                memory.content
            );
            let cost = crate::llm::agent::context::token_count(&line);
            if used + cost > cap {
                break;
            }
            used += cost;
            lines.push(line);
            ids.push(memory.id);
        }
        lines.reverse();
        (lines, ids)
    }

    /// Keyword search for the model's `search_memory` tool and the CLI.
    /// Covers the same memories recall can see: the project's and the global
    /// ones. `scope` and `category` narrow the result; `limit` caps it.
    pub async fn search(
        &self,
        project: &ProjectIdentity,
        query: &str,
        scope: SearchScope,
        category: Option<MemoryCategory>,
        limit: usize,
    ) -> Result<Vec<Memory>> {
        let Some(expr) = recall::fts_match_expr(query, None) else {
            return Ok(Vec::new());
        };
        let now = Utc::now();
        let hits = self
            .repo
            .fts_search(&expr, &project.id, now, KEYWORD_LIMIT)
            .await?;
        Ok(hits
            .into_iter()
            .map(|(memory, _)| memory)
            .filter(|m| match scope {
                SearchScope::All => true,
                SearchScope::Global => matches!(m.scope, MemoryScope::Global),
                SearchScope::Project => matches!(m.scope, MemoryScope::Project(_)),
            })
            .filter(|m| category.is_none_or(|c| m.category == c))
            .take(limit)
            .collect())
    }

    /// One memory by its full id.
    pub async fn get(&self, id: Uuid) -> Result<Option<Memory>> {
        self.repo.get(id).await
    }

    /// Delete a memory for good. `actor` records who asked: "user" or "model".
    pub async fn forget(&self, id: Uuid, actor: &str) -> Result<()> {
        let result = self.repo.delete(id, actor, Utc::now()).await;
        self.changed();
        result
    }

    /// The project's memories and the global ones, for `crustly memory list`.
    pub async fn list(
        &self,
        project: &ProjectIdentity,
        include_inactive: bool,
    ) -> Result<Vec<Memory>> {
        self.repo
            .list_for_project(&project.id, include_inactive)
            .await
    }

    /// Every memory in the database, for export.
    pub async fn all(&self) -> Result<Vec<Memory>> {
        self.repo.list_all().await
    }

    /// The audit trail of one memory: (event, actor, time).
    pub async fn events(&self, id: Uuid) -> Result<Vec<(String, String, chrono::DateTime<Utc>)>> {
        self.repo.events(id).await
    }

    /// Known projects: (id, root, name, active memory count).
    pub async fn projects(&self) -> Result<Vec<(ProjectId, String, String, i64)>> {
        self.repo.projects().await
    }

    /// Change the text of a memory. The new text is validated, scanned and
    /// checked for a duplicate in the same scope, like a save.
    pub async fn edit(
        &self,
        id: Uuid,
        text: &str,
        actor: &str,
    ) -> Result<std::result::Result<(), RejectReason>> {
        let Some(memory) = self.repo.get(id).await? else {
            return Ok(Err(RejectReason::NotFound));
        };
        if let Err(reason) = validate(text) {
            return Ok(Err(reason));
        }
        let content = normalize(text);
        if let Some(rule) = secret_scan::scan(&content) {
            return Ok(Err(RejectReason::Secret { rule }));
        }
        let hash = content_hash(&content);
        if let Some(other) = self.repo.find_by_hash(&memory.scope, &hash).await? {
            if other.id != id {
                return Ok(Err(RejectReason::Duplicate));
            }
        }
        self.repo
            .update_content(id, &content, &hash, actor, Utc::now())
            .await?;
        self.changed();
        // The old vector was deleted with the old text.
        if memory.status == MemoryStatus::Active {
            self.queue_embedding(id);
        }
        Ok(Ok(()))
    }

    /// Make a project memory global. Fails with a reason when it already is,
    /// or when the same text is already a global memory.
    pub async fn promote(&self, id: Uuid) -> Result<std::result::Result<(), RejectReason>> {
        let Some(memory) = self.repo.get(id).await? else {
            return Ok(Err(RejectReason::NotFound));
        };
        if matches!(memory.scope, MemoryScope::Global) {
            return Ok(Err(RejectReason::ScopeMismatch));
        }
        let hash = content_hash(&memory.content);
        if self
            .repo
            .find_by_hash(&MemoryScope::Global, &hash)
            .await?
            .is_some()
        {
            return Ok(Err(RejectReason::Duplicate));
        }
        self.repo.promote(id, "user", Utc::now()).await?;
        self.changed();
        Ok(Ok(()))
    }

    /// Move the memories of another project's root to `project`. Returns the
    /// number moved.
    pub async fn relink(&self, old_id: &ProjectId, project: &ProjectIdentity) -> Result<u64> {
        self.repo.upsert_project(project, Utc::now()).await?;
        let moved = self.repo.relink_project(old_id, &project.id).await?;
        self.changed();
        Ok(moved)
    }

    /// Attach path globs to a memory: at most five in all, each relative to
    /// the project root. A refusal says which glob was wrong.
    pub async fn add_paths(
        &self,
        id: Uuid,
        globs: &[String],
    ) -> Result<std::result::Result<(), String>> {
        if self.repo.get(id).await?.is_none() {
            return Ok(Err("no memory with that id".to_string()));
        }
        let mut valid = Vec::new();
        for glob in globs {
            match paths::validate_glob(glob) {
                Ok(v) => valid.push(v),
                Err(reason) => return Ok(Err(reason)),
            }
        }
        let mut all: std::collections::HashSet<String> =
            self.repo.paths_of(id).await?.into_iter().collect();
        all.extend(valid.iter().cloned());
        if all.len() > paths::MAX_GLOBS {
            return Ok(Err(format!(
                "a memory can name at most {} paths",
                paths::MAX_GLOBS
            )));
        }
        self.repo.add_paths(id, &valid).await?;
        self.changed();
        Ok(Ok(()))
    }

    /// Memories about `path` that this session has not been shown yet. `path`
    /// is a tool's path argument: relative to `working_dir`, or absolute; it
    /// is matched in its project-relative form, as globs are written. With
    /// code knowledge, memories anchored to a concept defined in that file
    /// come too (§23.3).
    ///
    /// Nothing is marked here: the caller passes the memories it actually
    /// sends to `mark_shown`, so one cut by a size cap is offered again later.
    pub async fn memories_for_path(
        &self,
        project: &ProjectIdentity,
        session: Uuid,
        path: &str,
        working_dir: &Path,
    ) -> Result<Vec<Memory>> {
        let Some(relative) = paths::project_relative(path, working_dir, &project.root) else {
            return Ok(Vec::new());
        };
        let mut hits: Vec<Uuid> = self
            .repo
            .path_globs_for(&project.id, Utc::now())
            .await?
            .into_iter()
            .filter(|(_, glob)| paths::matches(std::slice::from_ref(glob), &relative))
            .map(|(id, _)| id)
            .collect();
        // Memories anchored to a concept defined in this file (§23.3).
        hits.extend(self.anchored_in_file(&project.id, &relative).await);
        hits.sort();
        hits.dedup();
        let shown: Vec<Uuid> = match self.shown.lock() {
            Ok(shown) => hits
                .iter()
                .copied()
                .filter(|id| shown.contains(&(session, *id)))
                .collect(),
            Err(_) => Vec::new(),
        };
        let mut out = Vec::new();
        for id in hits.into_iter().filter(|id| !shown.contains(id)) {
            if let Some(memory) = self.repo.get(id).await? {
                out.push(memory);
            }
        }
        Ok(out)
    }

    /// Record that these memories were sent with a tool result in `session`.
    /// Each is sent once per session, since the tool result that carried it
    /// stays in the conversation.
    pub fn mark_shown(&self, session: Uuid, ids: &[Uuid]) {
        if let Ok(mut shown) = self.shown.lock() {
            for id in ids {
                shown.insert((session, *id));
            }
        }
    }

    /// Memories whose id starts with `prefix`, for the short ids shown to users.
    pub async fn find(&self, prefix: &str) -> Result<Vec<Memory>> {
        self.repo.find_by_prefix(prefix).await
    }

    /// Notices of saves since the last call, for the user to see.
    pub fn take_notices(&self) -> Vec<String> {
        match self.notices.lock() {
            Ok(mut notices) => std::mem::take(&mut *notices),
            Err(_) => Vec::new(),
        }
    }

    fn notify(&self, scope: &MemoryScope, category: &str, id: Uuid, content: &str) {
        let label = match scope {
            MemoryScope::Global => "global",
            MemoryScope::Project(_) => "project",
        };
        let short = id.simple().to_string();
        let line = format!(
            "{SAVED}{label} · {category}): {content} [m:{}]",
            &short[..8]
        );
        self.push_notice(line);
    }

    fn push_notice(&self, line: String) {
        if let Ok(mut notices) = self.notices.lock() {
            notices.push(line);
        }
    }
}

/// An embedder with the runtime that uses it.
pub type EmbedderParts = (Arc<dyn embed::Embedder>, semantic::EmbedRuntime);

/// The embedder and runtime that `[memory.embeddings]` asks for, or `None`
/// when semantic recall is off. An error names the setting that is wrong.
pub fn embedder_from_config(
    config: &crate::config::MemoryEmbeddingsConfig,
) -> Result<Option<EmbedderParts>, embed::EmbedError> {
    let runtime = semantic::EmbedRuntime {
        query_timeout: Duration::from_millis(config.query_timeout_ms),
        batch_size: config.batch_size,
        min_similarity: config.min_similarity,
        retry_delays: semantic::EmbedRuntime::default().retry_delays,
    };
    let settings = embed::EmbedSettings {
        base_url: config.base_url.clone(),
        model: config.model.clone(),
        prefixes: embed::Prefixes::for_model(
            &config.model,
            config.query_prefix.as_deref(),
            config.document_prefix.as_deref(),
        ),
        // Document batches may be slow; queries have their own, shorter limit.
        timeout: Duration::from_secs(30),
        api_key: config
            .api_key_env
            .as_ref()
            .and_then(|name| std::env::var(name).ok()),
    };
    match config.provider.as_str() {
        "ollama" => Ok(Some((
            Arc::new(embed::OllamaEmbedder::new(settings)?),
            runtime,
        ))),
        "openai-compatible" => Ok(Some((
            Arc::new(embed::OpenAiCompatibleEmbedder::new(settings)?),
            runtime,
        ))),
        _ => Ok(None),
    }
}

/// The memory_events actor for a source.
fn actor_for(source: MemorySource) -> &'static str {
    match source {
        MemorySource::User => "user",
        MemorySource::Tool => "model",
        MemorySource::Extracted => "extractor",
        MemorySource::Imported => "import",
        MemorySource::Consolidated => "consolidator",
    }
}
