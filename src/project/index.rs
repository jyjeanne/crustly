//! `.crustly/cache/index.db`: what was extracted from each file (spec §8.8).
//!
//! Disposable. A corrupt or outdated file is deleted and rebuilt, and when it
//! cannot be written the index lives in memory only. It never fails a run.

use super::inventory::{self, FileRecord, InventoryOptions};
use super::map::rank::{MapFile, RANKING_VERSION};
use super::symbols::{
    self, ExtractError, FileSymbols, Language, RefGroup, RefKind, Symbol, SymbolKind,
    EXTRACTOR_VERSION,
};
use super::{hex, ProjectError, StopSignal};
use crate::db::retry::{retry_db_operation, DbRetryConfig};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Changes with the tables below.
const INDEX_VERSION: &str = "1";
/// A file modified this close to being indexed is hashed again.
const RACY_NS: i64 = 2_000_000_000;
const KEPT_ANNOTATIONS: i64 = 500;
/// `status` warns above this size.
pub const LARGE_INDEX_BYTES: u64 = 100_000_000;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS files (
    path TEXT PRIMARY KEY, size INTEGER NOT NULL, mtime_ns INTEGER NOT NULL,
    sha256 BLOB NOT NULL, language TEXT, extractor_version INTEGER NOT NULL,
    indexed_at_ns INTEGER NOT NULL, idents TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS symbols (
    path TEXT NOT NULL REFERENCES files(path) ON DELETE CASCADE,
    name TEXT NOT NULL, owner TEXT, kind TEXT NOT NULL, line INTEGER NOT NULL,
    signature TEXT NOT NULL, is_public INTEGER NOT NULL, in_test INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS symbols_name ON symbols(name);
CREATE INDEX IF NOT EXISTS symbols_path ON symbols(path);
CREATE TABLE IF NOT EXISTS refs (
    path TEXT NOT NULL REFERENCES files(path) ON DELETE CASCADE,
    name TEXT NOT NULL, qualifier TEXT, kind TEXT NOT NULL,
    in_test INTEGER NOT NULL, count INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS refs_path ON refs(path);
CREATE TABLE IF NOT EXISTS imports (
    path TEXT NOT NULL REFERENCES files(path) ON DELETE CASCADE, ident TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS imports_path ON imports(path);
CREATE TABLE IF NOT EXISTS annotations (
    input_hash BLOB PRIMARY KEY, response TEXT NOT NULL, used_at INTEGER NOT NULL
);
";

#[derive(Debug, Clone)]
struct Entry {
    size: u64,
    mtime_ns: i64,
    sha256: Vec<u8>,
    language: Language,
    indexed_at_ns: i64,
    symbols: Arc<FileSymbols>,
}

pub struct Index {
    root: PathBuf,
    /// `None` when the file cannot be used.
    pool: Option<SqlitePool>,
    files: BTreeMap<String, Entry>,
    plain: Vec<String>,
    truncated: Vec<String>,
    /// Files whose extraction failed or timed out in the last refresh.
    pub failed: usize,
    /// Files read in the last refresh; the rest came from the index.
    pub read: usize,
}

pub fn index_path(root: &Path) -> PathBuf {
    root.join(".crustly").join("cache").join("index.db")
}

fn now_ns() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}

/// Delete the index and nothing else. Returns whether there was one.
pub fn clean(root: &Path) -> std::io::Result<bool> {
    let path = index_path(root);
    let existed = path.exists();
    for suffix in ["", "-wal", "-shm"] {
        let mut name = path.clone().into_os_string();
        name.push(suffix);
        match std::fs::remove_file(PathBuf::from(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(existed)
}

/// [`clean`] after a failed open. Windows cannot delete a file that is still
/// open, and a dropped connection closes a moment later, on its own thread.
async fn clean_after_use(root: &Path) -> bool {
    for _ in 0..20 {
        if clean(root).is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

async fn connect(root: &Path) -> anyhow::Result<SqlitePool> {
    let path = index_path(root);
    super::write::ensure_private_dir(root, "cache")?;
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .auto_vacuum(SqliteAutoVacuum::Incremental)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(2));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::raw_sql(SCHEMA).execute(&pool).await?;
    let version: Option<String> =
        sqlx::query_scalar("SELECT value FROM meta WHERE key = 'version'")
            .fetch_optional(&pool)
            .await?;
    match version.as_deref() {
        Some(INDEX_VERSION) => {}
        None => {
            sqlx::query("INSERT OR REPLACE INTO meta VALUES ('version', ?)")
                .bind(INDEX_VERSION)
                .execute(&pool)
                .await?;
        }
        Some(other) => {
            pool.close().await;
            anyhow::bail!("index version {other}");
        }
    }
    Ok(pool)
}

impl Index {
    /// Open the index of `root`; `reset` starts from nothing.
    pub async fn open(root: &Path, reset: bool) -> Self {
        let mut index = Self {
            root: root.to_path_buf(),
            pool: None,
            files: BTreeMap::new(),
            plain: Vec::new(),
            truncated: Vec::new(),
            failed: 0,
            read: 0,
        };
        for attempt in 0..2 {
            let pool = match connect(root).await {
                Ok(pool) => pool,
                Err(err) => {
                    tracing::debug!("repo map index unusable (attempt {attempt}): {err:#}");
                    if attempt == 0 && index_path(root).exists() && clean_after_use(root).await {
                        continue;
                    }
                    break;
                }
            };
            let loaded = if reset {
                sqlx::query("DELETE FROM files")
                    .execute(&pool)
                    .await
                    .map(|_| BTreeMap::new())
                    .map_err(anyhow::Error::from)
            } else {
                load(&pool).await
            };
            match loaded {
                Ok(files) => {
                    index.files = files;
                    index.pool = Some(pool);
                    break;
                }
                Err(err) => {
                    tracing::debug!("repo map index corrupt, rebuilding: {err:#}");
                    pool.close().await;
                    if !clean_after_use(root).await {
                        break;
                    }
                }
            }
        }
        index
    }

    /// Compare the files on disk with the index, extract what changed, and
    /// return the generation.
    pub async fn refresh(
        &mut self,
        options: &InventoryOptions,
        stop: &StopSignal,
    ) -> Result<String, ProjectError> {
        let started = std::time::Instant::now();
        let root = self.root.clone();
        let options = options.clone();
        let max_file_bytes = options.max_file_bytes;
        let signal = stop.clone();
        let inventory =
            tokio::task::spawn_blocking(move || inventory::scan(&root, &options, &signal))
                .await
                .map_err(|e| ProjectError::Discovery(e.to_string()))??;

        self.truncated = inventory.truncated.clone();
        self.plain.clear();
        let mut wanted: Vec<FileRecord> = Vec::new();
        let mut seen: Vec<&FileRecord> = Vec::new();
        for file in &inventory.files {
            match file.language {
                Some(language) if symbols::supports(language) && file.size <= max_file_bytes => {
                    seen.push(file);
                    let fresh = self.files.get(&file.path).is_some_and(|e| {
                        e.size == file.size
                            && e.mtime_ns == file.mtime_ns
                            && e.indexed_at_ns.saturating_sub(file.mtime_ns) > RACY_NS
                    });
                    if !fresh {
                        wanted.push(file.clone());
                    }
                }
                Some(language) if !symbols::supports(language) => {
                    self.plain.push(file.path.clone());
                }
                _ => {}
            }
        }
        let gone: Vec<String> = {
            let seen: std::collections::HashSet<&str> =
                seen.iter().map(|f| f.path.as_str()).collect();
            self.files
                .keys()
                .filter(|path| !seen.contains(path.as_str()))
                .cloned()
                .collect()
        };
        for path in &gone {
            self.files.remove(path);
        }

        let known: BTreeMap<String, Vec<u8>> = wanted
            .iter()
            .filter_map(|f| {
                self.files
                    .get(&f.path)
                    .map(|e| (f.path.clone(), e.sha256.clone()))
            })
            .collect();
        self.read = wanted.len();
        let root = self.root.clone();
        let signal = stop.clone();
        let results = tokio::task::spawn_blocking(move || {
            process(&root, wanted, &known, max_file_bytes, &signal)
        })
        .await
        .map_err(|e| ProjectError::Discovery(e.to_string()))?;

        self.failed = 0;
        let mut changed = Vec::new();
        let mut touched = Vec::new();
        for (file, result) in results {
            match result {
                Outcome::Same => {
                    if let Some(entry) = self.files.get_mut(&file.path) {
                        entry.mtime_ns = file.mtime_ns;
                        entry.indexed_at_ns = now_ns();
                        touched.push(file.path);
                    }
                }
                Outcome::Read {
                    sha256,
                    symbols,
                    failed,
                } => {
                    self.failed += usize::from(failed);
                    self.files.insert(
                        file.path.clone(),
                        Entry {
                            size: file.size,
                            mtime_ns: file.mtime_ns,
                            sha256,
                            language: file.language.expect("only code files are read"),
                            indexed_at_ns: now_ns(),
                            symbols: Arc::new(symbols),
                        },
                    );
                    changed.push(file.path);
                }
                Outcome::Unreadable => {
                    self.failed += 1;
                    self.files.remove(&file.path);
                }
            }
        }
        if stop.timed_out() && !self.truncated.iter().any(|t| t == "timeout") {
            self.truncated.push("timeout".to_string());
        }
        // Completed entries are kept even when the run is interrupted.
        if let Err(err) = self.save(&changed, &touched, &gone).await {
            tracing::debug!("repo map index not saved: {err:#}");
            self.pool = None;
        }
        tracing::debug!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            files = self.files.len(),
            read = self.read,
            changed = changed.len(),
            removed = gone.len(),
            failed = self.failed,
            "repo map index refreshed"
        );
        if stop.cancelled() {
            return Err(ProjectError::Interrupted);
        }
        Ok(self.generation())
    }

    /// Changes whenever the map could: file contents and code versions.
    fn generation(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(EXTRACTOR_VERSION.to_be_bytes());
        hash.update(RANKING_VERSION.to_be_bytes());
        for (path, entry) in &self.files {
            hash.update((path.len() as u32).to_be_bytes());
            hash.update(path.as_bytes());
            hash.update(&entry.sha256);
        }
        // The paths of other files are shown too.
        for path in &self.plain {
            hash.update((path.len() as u32).to_be_bytes());
            hash.update(path.as_bytes());
        }
        hex(&hash.finalize())
    }

    pub fn map_files(&self) -> Vec<MapFile> {
        self.files
            .iter()
            .map(|(path, e)| MapFile {
                path: path.clone(),
                language: e.language,
                symbols: e.symbols.clone(),
            })
            .collect()
    }

    pub fn plain_paths(&self) -> &[String] {
        &self.plain
    }

    pub fn truncated(&self) -> &[String] {
        &self.truncated
    }

    async fn save(
        &self,
        changed: &[String],
        touched: &[String],
        gone: &[String],
    ) -> anyhow::Result<()> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        if changed.is_empty() && touched.is_empty() && gone.is_empty() {
            return Ok(());
        }
        retry_db_operation(
            || self.save_once(pool, changed, touched, gone),
            &DbRetryConfig::default(),
        )
        .await?;
        if !gone.is_empty() {
            sqlx::query("PRAGMA incremental_vacuum")
                .execute(pool)
                .await?;
        }
        Ok(())
    }

    async fn save_once(
        &self,
        pool: &SqlitePool,
        changed: &[String],
        touched: &[String],
        gone: &[String],
    ) -> Result<(), sqlx::Error> {
        let mut tx = pool.begin().await?;
        for path in gone.iter().chain(changed) {
            sqlx::query("DELETE FROM files WHERE path = ?")
                .bind(path)
                .execute(&mut *tx)
                .await?;
        }
        for path in touched {
            let entry = &self.files[path];
            sqlx::query("UPDATE files SET mtime_ns = ?, indexed_at_ns = ? WHERE path = ?")
                .bind(entry.mtime_ns)
                .bind(entry.indexed_at_ns)
                .bind(path)
                .execute(&mut *tx)
                .await?;
        }
        for path in changed {
            let entry = &self.files[path];
            sqlx::query("INSERT INTO files VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(path)
                .bind(entry.size as i64)
                .bind(entry.mtime_ns)
                .bind(&entry.sha256)
                .bind(entry.language.as_str())
                .bind(EXTRACTOR_VERSION as i64)
                .bind(entry.indexed_at_ns)
                .bind(entry.symbols.idents.join("\n"))
                .execute(&mut *tx)
                .await?;
            for chunk in entry.symbols.symbols.chunks(100) {
                let mut insert = sqlx::QueryBuilder::new("INSERT INTO symbols ");
                insert.push_values(chunk, |mut row, s| {
                    row.push_bind(path)
                        .push_bind(&s.name)
                        .push_bind(&s.owner)
                        .push_bind(s.kind.as_str())
                        .push_bind(s.line as i64)
                        .push_bind(&s.signature)
                        .push_bind(s.is_public)
                        .push_bind(s.in_test);
                });
                insert.build().execute(&mut *tx).await?;
            }
            for chunk in entry.symbols.refs.chunks(150) {
                let mut insert = sqlx::QueryBuilder::new("INSERT INTO refs ");
                insert.push_values(chunk, |mut row, r| {
                    row.push_bind(path)
                        .push_bind(&r.name)
                        .push_bind(&r.qualifier)
                        .push_bind(r.kind.as_str())
                        .push_bind(r.in_test)
                        .push_bind(r.count as i64);
                });
                insert.build().execute(&mut *tx).await?;
            }
            for chunk in entry.symbols.imports.chunks(400) {
                let mut insert = sqlx::QueryBuilder::new("INSERT INTO imports ");
                insert.push_values(chunk, |mut row, ident| {
                    row.push_bind(path).push_bind(ident);
                });
                insert.build().execute(&mut *tx).await?;
            }
        }
        tx.commit().await
    }

    /// A cached model answer for this exact input.
    pub async fn annotation(&self, input_hash: &[u8]) -> Option<String> {
        let pool = self.pool.as_ref()?;
        let found: Option<String> =
            sqlx::query_scalar("SELECT response FROM annotations WHERE input_hash = ?")
                .bind(input_hash)
                .fetch_optional(pool)
                .await
                .ok()?;
        if found.is_some() {
            let _ = sqlx::query("UPDATE annotations SET used_at = ? WHERE input_hash = ?")
                .bind(now_ns())
                .bind(input_hash)
                .execute(pool)
                .await;
        }
        found
    }

    pub async fn keep_annotation(&self, input_hash: &[u8], response: &str) {
        let Some(pool) = &self.pool else {
            return;
        };
        let kept = async {
            sqlx::query("INSERT OR REPLACE INTO annotations VALUES (?, ?, ?)")
                .bind(input_hash)
                .bind(response)
                .bind(now_ns())
                .execute(pool)
                .await?;
            sqlx::query(
                "DELETE FROM annotations WHERE input_hash NOT IN \
                 (SELECT input_hash FROM annotations ORDER BY used_at DESC LIMIT ?)",
            )
            .bind(KEPT_ANNOTATIONS)
            .execute(pool)
            .await
        };
        if let Err(err) = kept.await {
            tracing::debug!("annotation not cached: {err}");
        }
    }
}

enum Outcome {
    /// The content is the indexed one.
    Same,
    Read {
        sha256: Vec<u8>,
        symbols: FileSymbols,
        failed: bool,
    },
    Unreadable,
}

/// Hash and extract `files` on several threads. The results are in the
/// order of the input whatever the number of threads.
fn process(
    root: &Path,
    files: Vec<FileRecord>,
    known: &BTreeMap<String, Vec<u8>>,
    max_file_bytes: u64,
    stop: &StopSignal,
) -> Vec<(FileRecord, Outcome)> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8)
        .min(files.len().div_ceil(8).max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(file) = files.get(i) else {
                return done;
            };
            if stop.should_stop() {
                return done;
            }
            done.push((i, one(root, file, known.get(&file.path), max_file_bytes)));
        }
    };
    let mut results: Vec<(usize, Outcome)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    results.sort_by_key(|(i, _)| *i);
    results
        .into_iter()
        .map(|(i, outcome)| (files[i].clone(), outcome))
        .collect()
}

fn one(root: &Path, file: &FileRecord, known: Option<&Vec<u8>>, max_file_bytes: u64) -> Outcome {
    let Some(text) = inventory::read_text(root, file, max_file_bytes) else {
        return Outcome::Unreadable;
    };
    let sha256 = Sha256::digest(text.as_bytes()).to_vec();
    if known == Some(&sha256) {
        return Outcome::Same;
    }
    let language = file.language.expect("only code files are read");
    let (symbols, failed) = match symbols::extract(&file.path, language, &text) {
        Ok(symbols) => (symbols, false),
        Err(err) => {
            if err == ExtractError::Timeout {
                tracing::debug!("E_PARSE_TIMEOUT in one file");
            }
            (FileSymbols::default(), true)
        }
    };
    Outcome::Read {
        sha256,
        symbols,
        failed,
    }
}

async fn load(pool: &SqlitePool) -> anyhow::Result<BTreeMap<String, Entry>> {
    let bad = |what: &str| anyhow::anyhow!("unknown {what} in the index");
    let mut files: BTreeMap<String, (Entry, FileSymbols)> = BTreeMap::new();
    let rows = sqlx::query(
        "SELECT path, size, mtime_ns, sha256, language, indexed_at_ns, idents FROM files \
         WHERE extractor_version = ?",
    )
    .bind(EXTRACTOR_VERSION as i64)
    .fetch_all(pool)
    .await?;
    let lines = |text: &str| -> Vec<String> { text.lines().map(String::from).collect() };
    for row in rows {
        let language: String = row.try_get("language")?;
        files.insert(
            row.try_get("path")?,
            (
                Entry {
                    size: row.try_get::<i64, _>("size")? as u64,
                    mtime_ns: row.try_get("mtime_ns")?,
                    sha256: row.try_get("sha256")?,
                    language: Language::parse(&language).ok_or_else(|| bad("language"))?,
                    indexed_at_ns: row.try_get("indexed_at_ns")?,
                    symbols: Arc::default(),
                },
                FileSymbols {
                    idents: lines(row.try_get("idents")?),
                    ..Default::default()
                },
            ),
        );
    }
    for row in sqlx::query(
        "SELECT path, name, owner, kind, line, signature, is_public, in_test FROM symbols \
         ORDER BY rowid",
    )
    .fetch_all(pool)
    .await?
    {
        if let Some((_, file)) = files.get_mut(row.try_get::<&str, _>(0)?) {
            file.symbols.push(Symbol {
                name: row.try_get(1)?,
                owner: row.try_get(2)?,
                kind: SymbolKind::parse(row.try_get(3)?).ok_or_else(|| bad("kind"))?,
                line: row.try_get::<i64, _>(4)? as u32,
                signature: row.try_get(5)?,
                is_public: row.try_get(6)?,
                in_test: row.try_get(7)?,
            });
        }
    }
    for row in
        sqlx::query("SELECT path, name, qualifier, kind, in_test, count FROM refs ORDER BY rowid")
            .fetch_all(pool)
            .await?
    {
        if let Some((_, file)) = files.get_mut(row.try_get::<&str, _>(0)?) {
            file.refs.push(RefGroup {
                name: row.try_get(1)?,
                qualifier: row.try_get(2)?,
                kind: RefKind::parse(row.try_get(3)?).ok_or_else(|| bad("kind"))?,
                in_test: row.try_get(4)?,
                count: row.try_get::<i64, _>(5)? as u32,
            });
        }
    }
    for row in sqlx::query("SELECT path, ident FROM imports ORDER BY rowid")
        .fetch_all(pool)
        .await?
    {
        if let Some((_, file)) = files.get_mut(row.try_get::<&str, _>(0)?) {
            file.imports.push(row.try_get(1)?);
        }
    }
    Ok(files
        .into_iter()
        .map(|(path, (mut entry, symbols))| {
            entry.symbols = Arc::new(symbols);
            (path, entry)
        })
        .collect())
}
