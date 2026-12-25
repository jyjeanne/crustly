//! Images attached to messages: checked, normalised, and copied once into
//! Crustly's own storage (ADR 0013).
//!
//! Everything else in Crustly holds an [`AttachmentRef`]. The bytes are read
//! back only for a model call, by `llm::agent::images`.
//!
//! Files live in `<directory of crustly.db>/attachments/<session>/<id>.png|jpg`.
//! A path comes from identifiers only; the user's file name never takes part.

pub mod image;

use crate::db::models::Attachment;
use crate::db::repository::AttachmentRepository;
use crate::db::Pool;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

pub use self::image::{ImageError, Normalised};

/// Largest file read from disk.
pub const MAX_SOURCE_BYTES: u64 = 20 * 1024 * 1024;
/// Largest file kept for sending: about 9.3 MB once in Base64.
pub const MAX_STORED_BYTES: usize = 7 * 1024 * 1024;
/// Largest side, in pixels.
pub const MAX_SIDE: u32 = 8000;
/// Largest area, in pixels.
pub const MAX_PIXELS: u64 = 40_000_000;
/// Memory a decoder may use.
pub const MAX_DECODE_BYTES: u64 = 200 * 1024 * 1024;
/// A file without a row is an orphan only after this long: it may be the
/// pending image of another running Crustly.
pub const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Characters kept of a file name.
const MAX_NAME_CHARS: usize = 100;

/// A stored image, as messages refer to it. It holds no image data.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AttachmentRef {
    pub id: Uuid,
    /// Number within the session, shown as `#1`, `#2`.
    pub number: u32,
    /// Original file name, sanitised, for display.
    pub name: String,
    /// `image/png` or `image/jpeg`.
    pub media_type: String,
    pub width: u32,
    pub height: u32,
    /// The stored file was missing, or its row unusable, when this was read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missing: bool,
}

impl AttachmentRef {
    /// `Image #1: before.png (1920×1080)`, sent just before the image.
    pub fn label(&self) -> String {
        format!(
            "Image #{}: {} ({}×{})",
            self.number, self.name, self.width, self.height
        )
    }

    /// The line shown in the transcript and above the input.
    pub fn display(&self) -> String {
        let missing = if self.missing { " (file missing)" } else { "" };
        format!("📎 #{} {}{missing}", self.number, self.name)
    }

    /// The file's path relative to the attachments directory.
    pub fn relative_path(&self, session: Uuid) -> String {
        relative_path(session, self.id, &self.media_type)
    }

    /// Rebuild a reference from its row. `None` when the row lacks what every
    /// row written by Crustly has. A row whose path is not the one Crustly
    /// gave it was edited: the image counts as missing.
    pub fn from_row(row: &Attachment, session: Uuid) -> Option<Self> {
        let mut reference = Self {
            id: row.id,
            number: row.number?,
            name: sanitise_name(row.original_name.as_deref().unwrap_or_default()),
            media_type: row.mime_type.clone()?,
            width: row.width?,
            height: row.height?,
            missing: false,
        };
        reference.missing = row.path.as_deref() != Some(&reference.relative_path(session));
        Some(reference)
    }
}

/// Extensions of the files offered as images. What a file is, its content
/// tells ([`image::normalise`]).
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];

/// An image attached and stored, not sent yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAttachment {
    pub reference: AttachmentRef,
    /// The session whose directory holds the file.
    pub session: Uuid,
    pub size_bytes: u64,
    /// What the user should know about the stored copy, such as a new format.
    pub notice: Option<String>,
}

impl PendingAttachment {
    /// The row that goes with `message`.
    pub fn row(&self, message: Uuid) -> Attachment {
        Attachment {
            id: self.reference.id,
            message_id: message,
            attachment_type: "image".to_string(),
            mime_type: Some(self.reference.media_type.clone()),
            path: Some(self.reference.relative_path(self.session)),
            size_bytes: i64::try_from(self.size_bytes).ok(),
            created_at: Utc::now(),
            original_name: Some(self.reference.name.clone()),
            width: Some(self.reference.width),
            height: Some(self.reference.height),
            number: Some(self.reference.number),
        }
    }
}

/// Why an image could not be attached.
#[derive(Debug, thiserror::Error)]
pub enum AttachError {
    #[error("{0}: no such file")]
    NotFound(String),
    #[error("{0} is not a regular file")]
    NotAFile(String),
    #[error("{name} cannot be read: {reason}")]
    Unreadable { name: String, reason: String },
    #[error("{0} is larger than {limit} MB", limit = MAX_SOURCE_BYTES / (1024 * 1024))]
    TooLarge(String),
    #[error("{name}: {source}")]
    Image {
        name: String,
        #[source]
        source: ImageError,
    },
    #[error("the image could not be stored: {0}")]
    Storage(String),
    #[error("there is nowhere to store images: the database is in memory")]
    NoStorage,
}

/// The directory that holds the images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentStore {
    root: PathBuf,
}

impl AttachmentStore {
    /// A store in `root`, which is created when the first image is stored.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The store next to the pool's database file. `None` in memory.
    pub fn for_pool(pool: &Pool) -> Option<Self> {
        let options = pool.connect_options();
        let file = options.get_filename();
        if file.as_os_str().is_empty() || file.to_string_lossy().starts_with("file:") {
            return None;
        }
        // A bare file name has an empty parent: the current directory.
        Some(Self::new(file.parent()?.join("attachments")))
    }

    /// Check an image file, normalise it, and copy it into the store.
    ///
    /// Decodes the image: call it from a blocking task.
    pub fn ingest(
        &self,
        session: Uuid,
        number: u32,
        source: &Path,
    ) -> Result<PendingAttachment, AttachError> {
        let name = sanitise_name(
            &source
                .file_name()
                .unwrap_or(source.as_os_str())
                .to_string_lossy(),
        );
        let bytes = read_source(source, &name)?;
        self.ingest_bytes(session, number, &name, bytes)
    }

    /// [`Self::ingest`] for the bytes of an image file.
    pub fn ingest_bytes(
        &self,
        session: Uuid,
        number: u32,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<PendingAttachment, AttachError> {
        let name = sanitise_name(name);
        let image = image::normalise(bytes).map_err(|source| AttachError::Image {
            name: name.clone(),
            source,
        })?;
        self.store(session, number, name, image)
    }

    /// [`Self::ingest`] for raw RGBA pixels, as a clipboard gives them.
    pub fn ingest_pixels(
        &self,
        session: Uuid,
        number: u32,
        name: &str,
        (width, height): (u32, u32),
        rgba: Vec<u8>,
    ) -> Result<PendingAttachment, AttachError> {
        let name = sanitise_name(name);
        let image =
            image::from_pixels(width, height, rgba).map_err(|source| AttachError::Image {
                name: name.clone(),
                source,
            })?;
        self.store(session, number, name, image)
    }

    /// Copy a stored image under a new identifier and number, to attach it
    /// to another message.
    pub fn copy(
        &self,
        session: Uuid,
        number: u32,
        original: &AttachmentRef,
    ) -> Result<PendingAttachment, AttachError> {
        let bytes = self
            .read(session, original)
            .map_err(|e| AttachError::Unreadable {
                name: original.name.clone(),
                reason: e.to_string(),
            })?;
        let image = Normalised {
            bytes,
            media_type: media_type(extension(&original.media_type)),
            width: original.width,
            height: original.height,
            notice: None,
        };
        self.store(session, number, original.name.clone(), image)
    }

    fn store(
        &self,
        session: Uuid,
        number: u32,
        name: String,
        image: Normalised,
    ) -> Result<PendingAttachment, AttachError> {
        let reference = AttachmentRef {
            id: Uuid::new_v4(),
            number,
            name,
            media_type: image.media_type.to_string(),
            width: image.width,
            height: image.height,
            missing: false,
        };
        self.write(&reference.relative_path(session), &image.bytes)
            .map_err(|e| AttachError::Storage(e.kind().to_string()))?;
        Ok(PendingAttachment {
            reference,
            session,
            size_bytes: image.bytes.len() as u64,
            notice: image.notice,
        })
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> std::io::Result<()> {
        let refused = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
        let (session, _) = relative.split_once('/').ok_or_else(refused)?;
        create_private_dir(&self.root)?;
        create_private_dir(&self.root.join(session))?;
        let path = self.path(relative).ok_or_else(refused)?;

        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let written = options
            .open(&path)
            .and_then(|mut file| file.write_all(bytes));
        if written.is_err() {
            let _ = std::fs::remove_file(&path);
        }
        written
    }

    /// The file `relative` names, or `None` unless it has the exact form
    /// Crustly writes and no symbolic link stands in for its directory.
    fn path(&self, relative: &str) -> Option<PathBuf> {
        let (session, file) = relative.split_once('/')?;
        let (id, extension) = file.split_once('.')?;
        if !is_canonical_uuid(session)
            || !is_canonical_uuid(id)
            || !matches!(extension, "png" | "jpg")
        {
            return None;
        }
        let directory = self.root.join(session);
        let is_directory = std::fs::symlink_metadata(&directory)
            .map(|m| m.is_dir())
            .unwrap_or(false);
        is_directory.then(|| directory.join(file))
    }

    /// The file of a stored image: a regular one, inside the store.
    pub fn file_of(&self, session: Uuid, reference: &AttachmentRef) -> Option<PathBuf> {
        if reference.missing {
            return None;
        }
        self.regular_file(&reference.relative_path(session))
            .map(|(path, _)| path)
    }

    /// The size of a stored image, `None` when its file is missing.
    pub fn size_of(&self, session: Uuid, reference: &AttachmentRef) -> Option<u64> {
        if reference.missing {
            return None;
        }
        self.regular_file(&reference.relative_path(session))
            .map(|(_, size)| size)
    }

    fn regular_file(&self, relative: &str) -> Option<(PathBuf, u64)> {
        let path = self.path(relative)?;
        let metadata = std::fs::symlink_metadata(&path).ok()?;
        metadata.is_file().then_some((path, metadata.len()))
    }

    /// The bytes of a stored image.
    pub fn read(&self, session: Uuid, reference: &AttachmentRef) -> std::io::Result<Vec<u8>> {
        let path = self
            .file_of(session, reference)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        std::fs::read(path)
    }

    /// Delete the files `relative` paths name. Anything but a path of the
    /// form Crustly writes is ignored, and a file that cannot be deleted is
    /// left to the next [`Self::remove_orphans`].
    pub fn delete(&self, relative: &[String]) {
        for name in relative {
            let Some((path, _)) = self.regular_file(name) else {
                continue;
            };
            if let Err(e) = std::fs::remove_file(&path) {
                tracing::warn!("Attachment {name} could not be deleted: {}", e.kind());
            }
            if let Some(directory) = path.parent() {
                // Only succeeds when it is empty.
                let _ = std::fs::remove_dir(directory);
            }
        }
    }

    /// Delete a pending image's file.
    pub fn discard(&self, pending: &PendingAttachment) {
        self.delete(&[pending.reference.relative_path(pending.session)]);
    }

    /// Delete the files no row names once they are older than `age`, and
    /// empty directories. Returns how many files went.
    pub fn remove_orphans(&self, known: &HashSet<String>, age: Duration) -> usize {
        let Ok(sessions) = std::fs::read_dir(&self.root) else {
            return 0;
        };
        let mut orphans = Vec::new();
        for session in sessions.flatten() {
            // `file_type` does not follow links.
            if !session.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let session_name = session.file_name().to_string_lossy().into_owned();
            if !is_canonical_uuid(&session_name) {
                continue;
            }
            for file in std::fs::read_dir(session.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let relative = format!("{session_name}/{}", file.file_name().to_string_lossy());
                let old = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .is_some_and(|elapsed| elapsed >= age);
                if old && !known.contains(&relative) {
                    orphans.push(relative);
                }
            }
            let _ = std::fs::remove_dir(session.path());
        }
        self.delete(&orphans);
        orphans.len()
    }

    /// The start-up cleanup: [`Self::remove_orphans`] against the database.
    pub async fn clean(self, pool: Pool) {
        // The rows must be known, or every image would look like an orphan.
        let known = match AttachmentRepository::new(pool).all_paths().await {
            Ok(paths) => paths.into_iter().collect(),
            Err(e) => {
                tracing::warn!("Attachment cleanup skipped: {e:#}");
                return;
            }
        };
        let removed =
            tokio::task::spawn_blocking(move || self.remove_orphans(&known, ORPHAN_AGE)).await;
        if let Ok(removed @ 1..) = removed {
            tracing::info!("Deleted {removed} orphaned attachment(s)");
        }
    }
}

/// The path of an image in the store, with `/` on every platform.
fn relative_path(session: Uuid, id: Uuid, media_type: &str) -> String {
    format!("{session}/{id}.{}", extension(media_type))
}

fn extension(media_type: &str) -> &'static str {
    if media_type == "image/jpeg" {
        "jpg"
    } else {
        "png"
    }
}

fn media_type(extension: &str) -> &'static str {
    if extension == "jpg" {
        "image/jpeg"
    } else {
        "image/png"
    }
}

fn is_canonical_uuid(text: &str) -> bool {
    Uuid::parse_str(text).is_ok_and(|id| id.to_string() == text)
}

fn create_private_dir(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

/// Read a file the user named. Errors never carry its directory.
fn read_source(source: &Path, name: &str) -> Result<Vec<u8>, AttachError> {
    let unreadable = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => AttachError::NotFound(name.to_string()),
        kind => AttachError::Unreadable {
            name: name.to_string(),
            reason: kind.to_string(),
        },
    };
    // Checked before opening: opening a pipe would wait for its writer.
    if !std::fs::metadata(source).map_err(unreadable)?.is_file() {
        return Err(AttachError::NotAFile(name.to_string()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(source)
        .map_err(unreadable)?
        .take(MAX_SOURCE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(AttachError::TooLarge(name.to_string()));
    }
    Ok(bytes)
}

/// A file name that is safe to show in a terminal and in a prompt: no control
/// or text-direction characters, 100 characters at most.
pub fn sanitise_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c,
                    '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        })
        .take(MAX_NAME_CHARS)
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "image".to_string()
    } else {
        clean.to_string()
    }
}

/// Split the arguments of `/attach` and its like into words. Quotes group.
///
/// A backslash escapes the next character, as in a shell, except on Windows,
/// where it separates directories.
pub fn split_arguments(text: &str) -> Result<Vec<String>, String> {
    split_words(text, cfg!(windows))
}

fn split_words(text: &str, keep_backslashes: bool) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            (c, Some(q)) if c == q => quote = None,
            ('\\', q) if !keep_backslashes && q != Some('\'') => {
                word.get_or_insert_default()
                    .push(chars.next().unwrap_or('\\'));
            }
            (c, Some(_)) => word.get_or_insert_default().push(c),
            ('"' | '\'', None) => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (c, None) if c.is_whitespace() => words.extend(word.take()),
            (c, None) => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err("a quote is not closed".to_string());
    }
    words.extend(word);
    Ok(words)
}

/// The path a word of `/attach` names, with a leading `~` expanded.
pub fn expand_path(word: &str) -> PathBuf {
    PathBuf::from(shellexpand::tilde(word).as_ref())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::image::tests::{jpeg, png};
    use super::*;

    pub(crate) fn store() -> (tempfile::TempDir, AttachmentStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = AttachmentStore::new(dir.path().join("attachments"));
        (dir, store)
    }

    fn files(store: &AttachmentStore) -> usize {
        walk(&store.root)
    }

    fn walk(dir: &Path) -> usize {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| {
                if e.path().is_dir() {
                    walk(&e.path())
                } else {
                    1
                }
            })
            .sum()
    }

    #[test]
    fn ingest_copies_the_file_under_its_identifier() {
        let (dir, store) = store();
        let session = Uuid::new_v4();
        let source = dir.path().join("my shot.jpg");
        let bytes = png(4, 3);
        // A PNG named .jpg is stored as a PNG (AT-01).
        std::fs::write(&source, &bytes).unwrap();
        let pending = store.ingest(session, 1, &source).unwrap();
        assert_eq!(pending.reference.name, "my shot.jpg");
        assert_eq!(pending.reference.media_type, "image/png");
        assert_eq!((pending.reference.width, pending.reference.height), (4, 3));

        // The original can change or go: the stored copy does not (AT-18).
        std::fs::write(&source, b"other").unwrap();
        assert_eq!(store.read(session, &pending.reference).unwrap(), bytes);
        let path = store.file_of(session, &pending.reference).unwrap();
        assert!(!path.to_string_lossy().contains("shot"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }

        store.discard(&pending);
        assert_eq!(files(&store), 0);
    }

    #[test]
    fn bad_sources_are_refused_with_the_reason() {
        let (dir, store) = store();
        let session = Uuid::new_v4();
        let attach = |name: &str| {
            store
                .ingest(session, 1, &dir.path().join(name))
                .unwrap_err()
                .to_string()
        };
        assert_eq!(attach("none.png"), "none.png: no such file");
        std::fs::create_dir(dir.path().join("folder.png")).unwrap();
        assert_eq!(attach("folder.png"), "folder.png is not a regular file");
        std::fs::write(dir.path().join("text.png"), "hello").unwrap();
        assert!(attach("text.png").contains("not a PNG, JPEG, WebP or GIF image"));
        let big = std::fs::File::create(dir.path().join("big.png")).unwrap();
        big.set_len(MAX_SOURCE_BYTES + 1).unwrap();
        assert_eq!(attach("big.png"), "big.png is larger than 20 MB");
        assert_eq!(files(&store), 0);
    }

    #[test]
    fn deletion_stays_inside_the_store() {
        let (dir, store) = store();
        let session = Uuid::new_v4();
        let pending = store.ingest_bytes(session, 1, "a", png(2, 2)).unwrap();
        let outside = dir.path().join("x");
        std::fs::write(&outside, "keep").unwrap();
        let id = Uuid::new_v4();
        store.delete(&[
            "../../x".into(),
            "../x".into(),
            outside.to_string_lossy().into_owned(),
            format!("{session}/../../x"),
            format!("{session}/{id}.txt"),
        ]);
        #[cfg(unix)]
        {
            // A session directory, then a file, that are symbolic links.
            let other = Uuid::new_v4();
            let target = dir.path().join("elsewhere");
            std::fs::create_dir(&target).unwrap();
            let victim = target.join(format!("{id}.png"));
            std::fs::write(&victim, "keep").unwrap();
            std::os::unix::fs::symlink(&target, store.root.join(other.to_string())).unwrap();
            let link = store.root.join(format!("{session}/{id}.png"));
            std::os::unix::fs::symlink(&victim, &link).unwrap();
            store.delete(&[format!("{other}/{id}.png"), format!("{session}/{id}.png")]);
            store.remove_orphans(&HashSet::new(), Duration::MAX);
            assert!(victim.exists());
            std::fs::remove_file(link).unwrap();
        }
        assert!(outside.exists());
        assert!(store.size_of(session, &pending.reference).is_some());
    }

    #[test]
    fn orphans_go_only_when_old_and_unknown() {
        let (_dir, store) = store();
        let session = Uuid::new_v4();
        let known = store.ingest_bytes(session, 1, "a", png(2, 2)).unwrap();
        let orphan = store.ingest_bytes(session, 2, "b", jpeg(2, 2)).unwrap();
        let rows = HashSet::from([known.reference.relative_path(session)]);
        assert_eq!(store.remove_orphans(&rows, ORPHAN_AGE), 0);
        assert_eq!(store.remove_orphans(&rows, Duration::ZERO), 1);
        assert!(store.size_of(session, &orphan.reference).is_none());
        assert!(store.size_of(session, &known.reference).is_some());
        assert_eq!(store.remove_orphans(&HashSet::new(), Duration::ZERO), 1);
        assert_eq!(std::fs::read_dir(&store.root).unwrap().count(), 0);
    }

    #[test]
    fn an_edited_row_counts_as_missing() {
        let (_dir, store) = store();
        let session = Uuid::new_v4();
        let pending = store.ingest_bytes(session, 7, "a.png", png(2, 2)).unwrap();
        let mut row = pending.row(Uuid::new_v4());
        assert_eq!(
            AttachmentRef::from_row(&row, session),
            Some(pending.reference)
        );
        for path in ["../../x", "/etc/passwd", ""] {
            row.path = Some(path.into());
            let reference = AttachmentRef::from_row(&row, session).unwrap();
            assert!(reference.missing && store.size_of(session, &reference).is_none());
            assert_eq!(reference.display(), "📎 #7 a.png (file missing)");
        }
    }

    #[test]
    fn names_are_safe_to_display() {
        assert_eq!(sanitise_name("a\u{1b}[31m\n\u{202e}b.png"), "a[31mb.png");
        assert_eq!(sanitise_name(&"é".repeat(300)).chars().count(), 100);
        assert_eq!(sanitise_name("\u{7}"), "image");
    }

    #[test]
    fn arguments_split_like_a_shell_except_for_windows_paths() {
        let unix = |t| split_words(t, false).unwrap();
        let windows = |t| split_words(t, true).unwrap();
        assert_eq!(
            unix(r#"a.png "my shot.png" 'x y' b\ c.png"#),
            ["a.png", "my shot.png", "x y", "b c.png"]
        );
        assert_eq!(
            windows(r#"D:\img\a.png "C:\My Files\b.png""#),
            [r"D:\img\a.png", r"C:\My Files\b.png"]
        );
        assert!(split_words("\"open", false).is_err());
        assert!(unix("  ").is_empty());
        let home = dirs::home_dir().unwrap();
        assert_eq!(expand_path("~/a.png"), home.join("a.png"));
    }
}
