//! Semantic recall: embedding memories in the background, searching them by
//! meaning, and the cached index they are searched through (docs/improve-memory.md
//! §6.4, §6.5, §9.4, §11.4; tasks P2.7, P2.8 wiring and P2.9).
//!
//! Saving a memory never waits for its vector. The memory is queued, a
//! background worker embeds it in batches, and until then keyword recall
//! still finds it. Failed embeddings are retried with backoff and otherwise
//! left for the next backfill.

use super::consolidate::MERGE_LOW;
use super::embed::{EmbedError, EmbedPurpose, Embedder};
use super::model::{Memory, ProjectId};
use super::vector_index::VectorIndex;
use crate::db::repository::MemoryRepository;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

/// Queue capacity. A full queue drops the id; the backfill picks it up later.
const QUEUE_CAPACITY: usize = 256;

/// Nearest memories kept per request before the threshold and budget apply.
pub const SEMANTIC_CANDIDATES: usize = 20;

/// Two selected memories this similar are one memory told twice (§9.4).
pub const NEAR_DUPLICATE: f32 = 0.92;

/// Lines to show the user, shared with the background worker.
pub type Notices = Arc<std::sync::Mutex<Vec<String>>>;

/// How semantic search is run.
#[derive(Debug, Clone)]
pub struct EmbedRuntime {
    /// Longest wait for a query embedding; after it, keyword recall alone.
    pub query_timeout: Duration,
    /// Memories embedded per call.
    pub batch_size: usize,
    /// Cosine similarity below which a memory is not relevant.
    pub min_similarity: f32,
    /// Waits between retries of a failed embedding call.
    pub retry_delays: Vec<Duration>,
}

impl Default for EmbedRuntime {
    fn default() -> Self {
        Self {
            query_timeout: Duration::from_millis(1500),
            batch_size: 16,
            min_similarity: 0.35,
            retry_delays: vec![
                Duration::from_secs(1),
                Duration::from_secs(4),
                Duration::from_secs(16),
            ],
        }
    }
}

/// What the store holds once an embedder is configured.
pub struct EmbedHandle {
    pub embedder: Arc<dyn Embedder>,
    pub queue: mpsc::Sender<Uuid>,
    pub runtime: EmbedRuntime,
}

/// The index for one project and model, valid while the generation matches.
pub struct CachedIndex {
    pub project: ProjectId,
    pub generation: u64,
    pub index: Arc<VectorIndex>,
}

/// Embed `texts` with retries: the first attempt, then one more per delay.
pub async fn embed_with_retries(
    embedder: &dyn Embedder,
    purpose: EmbedPurpose,
    texts: &[String],
    retry_delays: &[Duration],
) -> Result<Vec<Vec<f32>>, EmbedError> {
    let mut attempt = 0;
    loop {
        match embedder.embed(purpose, texts).await {
            Ok(vectors) => return Ok(vectors),
            Err(err) => match retry_delays.get(attempt) {
                Some(delay) => {
                    tracing::debug!("embedding attempt {} failed, retrying: {err}", attempt + 1);
                    tokio::time::sleep(*delay).await;
                    attempt += 1;
                }
                None => return Err(err),
            },
        }
    }
}

/// Embed `memories` as documents and store the vectors. Bumps `generation`
/// so cached indexes are rebuilt. Returns how many were stored.
pub async fn embed_and_store(
    repo: &MemoryRepository,
    embedder: &dyn Embedder,
    memories: &[Memory],
    retry_delays: &[Duration],
    generation: &AtomicU64,
    notices: &Notices,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<usize, EmbedError> {
    if memories.is_empty() {
        return Ok(0);
    }
    let texts: Vec<String> = memories.iter().map(|m| m.content.clone()).collect();
    let vectors =
        embed_with_retries(embedder, EmbedPurpose::Document, &texts, retry_delays).await?;
    let mut stored = 0;
    for (memory, vector) in memories.iter().zip(&vectors) {
        match repo
            .put_embedding(memory.id, embedder.model_id(), vector, now)
            .await
        {
            Ok(()) => stored += 1,
            Err(err) => tracing::warn!("could not store a memory vector: {err:#}"),
        }
    }
    // First, so that a restated old fact cannot archive its own correction.
    let model = embedder.model_id();
    let active: Vec<Memory> = match hold_restated(repo, model, memories, notices, now).await {
        Ok(held) => memories
            .iter()
            .filter(|m| !held.contains(&m.id))
            .cloned()
            .collect(),
        Err(err) => {
            tracing::warn!("check against replaced memories failed: {err:#}");
            memories.to_vec()
        }
    };
    generation.fetch_add(1, Ordering::SeqCst);
    if let Err(err) = archive_near_duplicates(repo, model, &active, now).await {
        tracing::warn!("near-duplicate check failed: {err:#}");
    }
    Ok(stored)
}

/// Embed every active memory that lacks a vector for the model, in batches.
/// Stops at the first failure, which is left for the next run.
pub async fn backfill(
    repo: &MemoryRepository,
    embedder: &dyn Embedder,
    runtime: &EmbedRuntime,
    generation: &AtomicU64,
    notices: &Notices,
) -> Result<usize, EmbedError> {
    let mut total = 0;
    loop {
        let batch = repo
            .missing_embeddings(embedder.model_id(), runtime.batch_size as i64)
            .await
            .map_err(|e| EmbedError::Transport(format!("reading memories: {e:#}")))?;
        if batch.is_empty() {
            return Ok(total);
        }
        total += embed_and_store(
            repo,
            embedder,
            &batch,
            &runtime.retry_delays,
            generation,
            notices,
            chrono::Utc::now(),
        )
        .await?;
    }
}

/// Start the background worker. It backfills first, then embeds queued
/// memories in batches until the queue closes.
pub fn spawn_worker(
    repo: MemoryRepository,
    embedder: Arc<dyn Embedder>,
    runtime: EmbedRuntime,
    generation: Arc<AtomicU64>,
    notices: Notices,
    mut queue: mpsc::Receiver<Uuid>,
) {
    tokio::spawn(async move {
        if let Err(err) = backfill(&repo, embedder.as_ref(), &runtime, &generation, &notices).await
        {
            tracing::warn!("memory backfill stopped: {err}");
        }
        while let Some(first) = queue.recv().await {
            let mut ids = vec![first];
            while ids.len() < runtime.batch_size {
                match queue.try_recv() {
                    Ok(id) => ids.push(id),
                    Err(_) => break,
                }
            }
            let mut memories = Vec::new();
            for id in ids {
                // A memory forgotten while queued is simply skipped.
                if let Ok(Some(memory)) = repo.get(id).await {
                    if memory.status == super::model::MemoryStatus::Active {
                        memories.push(memory);
                    }
                }
            }
            if let Err(err) = embed_and_store(
                &repo,
                embedder.as_ref(),
                &memories,
                &runtime.retry_delays,
                &generation,
                &notices,
                chrono::Utc::now(),
            )
            .await
            {
                tracing::warn!("memory embedding failed, will retry at the next backfill: {err}");
            }
        }
    });
}

/// A new queue for the worker, and its sending end.
pub fn queue() -> (mpsc::Sender<Uuid>, mpsc::Receiver<Uuid>) {
    mpsc::channel(QUEUE_CAPACITY)
}

/// The index of `project`'s vectors for the embedder's model, rebuilt when
/// the generation has moved on. Vectors of the wrong size are left out.
pub async fn current_index(
    cache: &std::sync::Mutex<Option<CachedIndex>>,
    generation: &AtomicU64,
    repo: &MemoryRepository,
    project: &ProjectId,
    model: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<Arc<VectorIndex>> {
    let wanted = generation.load(Ordering::SeqCst);
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.as_ref() {
            if cached.project == *project
                && cached.generation == wanted
                && cached.index.model() == model
            {
                return Ok(cached.index.clone());
            }
        }
    }
    let entries = repo.vectors_for(project, model, now).await?;
    let dimensions = entries.first().map(|(_, v)| v.len()).unwrap_or(0);
    let entries: Vec<(Uuid, Vec<f32>)> = entries
        .into_iter()
        .filter(|(_, v)| v.len() == dimensions)
        .collect();
    let index = Arc::new(VectorIndex::from_entries(model, dimensions, entries)?);
    if let Ok(mut guard) = cache.lock() {
        *guard = Some(CachedIndex {
            project: project.clone(),
            generation: wanted,
            index: index.clone(),
        });
    }
    Ok(index)
}

/// Normalised similarity (§9.4): 0 at the threshold, 1 for an identical text.
pub fn normalise(cosine: f32, min_similarity: f32) -> f64 {
    let span = (1.0 - min_similarity).max(1e-6);
    f64::from((cosine - min_similarity) / span).clamp(0.0, 1.0)
}

/// Drop a memory when an earlier-kept one says the same thing (§9.4). The
/// order of `selected` decides which of the two stays. Two that may contradict
/// each other are both sent: dropping one would hide the disagreement.
pub fn drop_near_duplicates(selected: Vec<Memory>, index: &VectorIndex) -> Vec<Memory> {
    let mut kept: Vec<Memory> = Vec::new();
    for memory in selected {
        let repeats = kept.iter().any(|k| {
            index
                .similarity_between(&memory.id, &k.id)
                .is_some_and(|s| s >= NEAR_DUPLICATE)
                && !matches!(near_duplicate(&memory, k), NearDuplicate::Conflict { .. })
        });
        if !repeats {
            kept.push(memory);
        }
    }
    kept
}

/// What a semantic search of one request found.
pub struct SemanticHits {
    /// Normalised similarity per memory, for the memories above the threshold.
    pub scores: std::collections::HashMap<Uuid, f64>,
    pub index: Arc<VectorIndex>,
}

/// What to do with two memories that read almost the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NearDuplicate<'a> {
    /// They are not two copies of one memory: keep both.
    Distinct,
    /// One memory told twice: archive this copy.
    Archive(&'a Memory),
    /// The one the user saved is older, and the newer one says something else,
    /// perhaps the contrary: keep both, for the user to settle. `reversed` when
    /// a negation or a number sets them apart; otherwise it may be a paraphrase.
    Conflict { reversed: bool },
}

/// Judge two memories that are close in meaning.
///
/// - Episodes are records of different sessions, alike in shape: distinct.
/// - Memories of different categories say different kinds of things: distinct.
/// - A memory the user saved beats one they did not, unless the other is newer
///   and may contradict it: "no longer uses MySQL" is close to "uses MySQL".
/// - Otherwise the newer one stays: a near-copy saved later is usually a
///   correction ("listens on port 8080" after "port 8081").
///
/// The ordering is total (ties broken by id), so the outcome does not
/// depend on which of the two is checked first.
pub fn near_duplicate<'a>(a: &'a Memory, b: &'a Memory) -> NearDuplicate<'a> {
    use super::model::{MemoryCategory, MemorySource};
    if a.category == MemoryCategory::Episode
        || b.category == MemoryCategory::Episode
        || a.category != b.category
    {
        return NearDuplicate::Distinct;
    }
    let a_user = a.source == MemorySource::User;
    let b_user = b.source == MemorySource::User;
    if a_user != b_user {
        let (user, other) = if a_user { (a, b) } else { (b, a) };
        if other.created_at >= user.created_at && may_contradict(&user.content, &other.content) {
            let reversed = reverses(&user.content, &other.content);
            return NearDuplicate::Conflict { reversed };
        }
        return NearDuplicate::Archive(other);
    }
    let a_newer = (a.created_at, a.id.to_string()) > (b.created_at, b.id.to_string());
    NearDuplicate::Archive(if a_newer { b } else { a })
}

/// Words that turn a statement around, in English and French.
const NEGATIONS: &[&str] = &[
    "no", "not", "never", "none", "without", "cannot", "stop", "stopped", "avoid", "dropped",
    "removed", "except", "ne", "n", "pas", "plus", "jamais", "sans", "aucun", "aucune", "sauf",
];

/// Words that add nothing to a statement.
const FILLER: &[&str] = &[
    "a", "an", "the", "this", "that", "it", "is", "are", "we", "our", "project", "user", "le",
    "la", "les", "l", "un", "une", "ce", "projet", "est",
];

/// The words of a statement that carry meaning, lower-case, plurals joined.
fn content_words(text: &str) -> std::collections::HashSet<String> {
    text.to_lowercase()
        .replace('\u{2019}', "'")
        .replace("n't", " not")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(|w| match w.strip_suffix('s') {
            Some(stem) if stem.len() > 2 && !NEGATIONS.contains(&w) => stem.to_string(),
            _ => w.to_string(),
        })
        .collect()
}

/// Whether `newer` may say something else than `older`. Similar vectors do
/// not tell, so this errs on the side of yes: any new word counts, and so does
/// a negation found in only one of them.
fn may_contradict(older: &str, newer: &str) -> bool {
    !content_words(newer).is_subset(&content_words(older)) || reverses(older, newer)
}

/// Whether only one of the two has a negation or a number: the differences
/// that turn a statement around in otherwise like words.
fn reverses(a: &str, b: &str) -> bool {
    content_words(a)
        .symmetric_difference(&content_words(b))
        .any(|w| NEGATIONS.contains(&w.as_str()) || w.chars().any(|c| c.is_ascii_digit()))
}

/// Whether `text` restates a corrected memory: `score` is its similarity to
/// `old`, `to_correction` to what replaced it.
///
/// Rewordings of a fact score as low as 0.80 with nomic-embed-text, where
/// plain neighbours ("uses Redis") are found too. Below `NEAR_DUPLICATE`, the
/// text must therefore have the very words the correction took out ("MySQL",
/// when "uses MySQL" became "uses PostgreSQL").
fn restates(
    text: &str,
    old: &str,
    correction: &str,
    score: f32,
    to_correction: Option<f32>,
) -> bool {
    if score < MERGE_LOW || to_correction.is_some_and(|c| c > score) || reverses(old, text) {
        return false;
    }
    if score >= NEAR_DUPLICATE {
        return true;
    }
    let kept = content_words(correction);
    let mut removed = content_words(old);
    removed.retain(|w| !kept.contains(w));
    !removed.is_empty() && removed.is_subset(&content_words(text))
}

/// Hold the extracted memories that restate, in other words, a memory the user
/// has corrected (see `MemoryStore::save`, which catches the same words).
/// Returns the ids held.
async fn hold_restated(
    repo: &MemoryRepository,
    model: &str,
    memories: &[Memory],
    notices: &Notices,
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<std::collections::HashSet<Uuid>> {
    use super::vector::similarity;
    let mut held = std::collections::HashSet::new();
    for memory in memories {
        let pairs = repo.replaced_vectors_for(memory.id, model).await?;
        let restated = pairs.iter().any(|old| {
            let Ok(score) = similarity(&old.mine, &old.vector) else {
                return false;
            };
            let to_correction = old
                .correction
                .as_ref()
                .and_then(|c| similarity(&old.mine, c).ok());
            restates(
                &memory.content,
                &old.content,
                &old.correction_content,
                score,
                to_correction,
            )
        });
        if restated {
            repo.hold(memory.id, "consolidator", now).await?;
            tracing::info!(
                "memory {} restates one that was replaced; held for review",
                memory.id
            );
            // It was announced as remembered when it was saved.
            if let Ok(mut notices) = notices.lock() {
                notices.push(format!(
                    "Held for review, since it restates a replaced memory: {} [m:{}] (crustly memory review)",
                    memory.content,
                    &memory.id.simple().to_string()[..8]
                ));
            }
            held.insert(memory.id);
        }
    }
    Ok(held)
}

/// Archive memories that repeat another memory in the same project (P2.10),
/// by the rules of [`near_duplicate`]. Global memories are not
/// checked here: their vectors are looked up per project.
pub async fn archive_near_duplicates(
    repo: &MemoryRepository,
    model: &str,
    memories: &[Memory],
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<usize> {
    use super::model::{MemoryScope, MemoryStatus};
    use super::vector::similarity;
    let mut archived = 0;
    for memory in memories {
        let MemoryScope::Project(project) = &memory.scope else {
            continue;
        };
        let vectors = repo.vectors_for(project, model, now).await?;
        let Some((_, mine)) = vectors.iter().find(|(id, _)| *id == memory.id) else {
            continue;
        };
        for (other_id, theirs) in &vectors {
            if *other_id == memory.id {
                continue;
            }
            let Ok(score) = similarity(mine, theirs) else {
                continue;
            };
            if score < NEAR_DUPLICATE {
                continue;
            }
            let Some(other) = repo.get(*other_id).await? else {
                continue;
            };
            if other.scope != memory.scope || other.status != MemoryStatus::Active {
                continue;
            }
            match near_duplicate(memory, &other) {
                NearDuplicate::Archive(loser) if loser.id == other.id => {
                    repo.archive(other.id, "consolidator", now).await?;
                    archived += 1;
                }
                NearDuplicate::Archive(_) => {
                    repo.archive(memory.id, "consolidator", now).await?;
                    archived += 1;
                    break;
                }
                NearDuplicate::Distinct | NearDuplicate::Conflict { .. } => {}
            }
        }
    }
    Ok(archived)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::model::{MemoryCategory, MemoryScope, MemorySource, MemoryStatus};
    use chrono::{DateTime, Duration};
    use uuid::Uuid;

    fn memory(category: MemoryCategory, source: MemorySource, age_days: i64) -> Memory {
        let at = DateTime::from_timestamp(1_800_000_000, 0).unwrap() - Duration::days(age_days);
        Memory {
            id: Uuid::new_v4(),
            scope: MemoryScope::Project("p".into()),
            category,
            content: "text".into(),
            source,
            importance: 3,
            status: MemoryStatus::Active,
            superseded_by: None,
            created_at: at,
            updated_at: at,
            last_recalled_at: None,
            recall_count: 0,
            expires_at: None,
        }
    }

    fn loser(a: &Memory, b: &Memory) -> Option<Uuid> {
        match near_duplicate(a, b) {
            NearDuplicate::Archive(m) => Some(m.id),
            _ => None,
        }
    }

    #[test]
    fn the_newer_near_duplicate_stays() {
        let old = memory(MemoryCategory::Fact, MemorySource::Extracted, 5);
        let new = memory(MemoryCategory::Fact, MemorySource::Extracted, 0);
        assert_eq!(loser(&old, &new), Some(old.id));
        assert_eq!(
            loser(&new, &old),
            Some(old.id),
            "whichever is checked first"
        );
    }

    #[test]
    fn a_user_memory_beats_a_newer_one_the_user_did_not_save() {
        let user = memory(MemoryCategory::Fact, MemorySource::User, 5);
        let model = memory(MemoryCategory::Fact, MemorySource::Extracted, 0);
        assert_eq!(loser(&user, &model), Some(model.id));
        assert_eq!(loser(&model, &user), Some(model.id));
    }

    #[test]
    fn a_newer_memory_that_may_contradict_the_users_is_a_conflict() {
        let said = |source, age, content: &str| Memory {
            content: content.into(),
            ..memory(MemoryCategory::Fact, source, age)
        };
        let user = said(MemorySource::User, 5, "The project uses MySQL");
        let negated = said(
            MemorySource::Extracted,
            0,
            "The project no longer uses MySQL",
        );
        assert_eq!(
            near_duplicate(&user, &negated),
            NearDuplicate::Conflict { reversed: true }
        );
        assert_eq!(
            near_duplicate(&negated, &user),
            NearDuplicate::Conflict { reversed: true }
        );

        let other_words = said(MemorySource::Extracted, 0, "MySQL is the database here");
        assert_eq!(
            near_duplicate(&user, &other_words),
            NearDuplicate::Conflict { reversed: false }
        );

        // An older one is not news: what the user saved after it wins.
        let older = said(
            MemorySource::Extracted,
            9,
            "The project no longer uses MySQL",
        );
        assert_eq!(loser(&user, &older), Some(older.id));
        // Both from the same source: the newer one is the correction.
        let mine = said(MemorySource::User, 0, "The project no longer uses MySQL");
        assert_eq!(loser(&user, &mine), Some(user.id));
    }

    /// Similarities measured with nomic-embed-text.
    #[test]
    fn a_reworded_old_fact_is_told_from_its_neighbours() {
        let check = |text, score, to_correction| {
            restates(
                text,
                "The project uses MySQL.",
                "The project uses PostgreSQL.",
                score,
                Some(to_correction),
            )
        };
        assert!(check("The database is MySQL.", 0.843, 0.766));
        assert!(check("Data is stored in MySQL.", 0.805, 0.713));
        for (text, score, to_correction) in [
            ("The project uses Docker.", 0.821, 0.814),
            ("The project no longer uses MySQL.", 0.946, 0.874),
            ("MySQL was dropped.", 0.800, 0.716),
            ("MySQL backups are kept in /srv/backup.", 0.752, 0.685),
            (
                "The project migrated from MySQL to PostgreSQL.",
                0.848,
                0.875,
            ),
        ] {
            assert!(!check(text, score, to_correction), "{text}");
        }
        // The correction took no word out: only a near-copy is a restatement.
        let (old, new) = ("Uses MySQL", "Uses MySQL and Redis");
        assert!(!restates("The database is MySQL", old, new, 0.85, None));
        assert!(restates("The project uses MySQL", old, new, 0.95, None));
    }

    #[test]
    fn only_a_repeat_cannot_contradict() {
        for (older, newer) in [
            ("The project uses MySQL", "uses MySQL."),
            ("Use tabs", "The project uses tabs"),
        ] {
            assert!(!may_contradict(older, newer), "{older} / {newer}");
        }
        for (older, newer) in [
            ("Uses MySQL", "Doesn't use MySQL"),
            ("Uses MySQL", "Doesn\u{2019}t use MySQL"),
            ("No longer uses MySQL", "Uses MySQL"),
            ("Listens on port 8081", "Listens on port 8080"),
            ("Uses MySQL", "Uses MySQL only in tests"),
            ("Le projet utilise MySQL", "Le projet n'utilise plus MySQL"),
        ] {
            assert!(may_contradict(older, newer), "{older} / {newer}");
        }
    }

    #[test]
    fn episodes_and_different_categories_are_both_kept() {
        let a = memory(MemoryCategory::Episode, MemorySource::Extracted, 5);
        let b = memory(MemoryCategory::Episode, MemorySource::Extracted, 0);
        assert_eq!(loser(&a, &b), None);
        let fact = memory(MemoryCategory::Fact, MemorySource::User, 5);
        let lesson = memory(MemoryCategory::Lesson, MemorySource::User, 0);
        assert_eq!(loser(&fact, &lesson), None);
    }
}
