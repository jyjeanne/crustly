//! The repo map in the system prompt (docs/project-intelligence.md §8.6).
//!
//! Built once per session and then frozen, so that it never changes a part
//! of the prompt the provider has cached; renewed only by a compaction.

use crate::project::inventory::InventoryOptions;
use crate::project::map::{self, MapRequest, MapService};
use crate::project::{root, StopSignal};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use uuid::Uuid;

/// A session does not wait longer for its map. The index is still completed
/// in the background, for the next one.
pub const DEFAULT_WAIT: Duration = Duration::from_millis(500);
const BUILD_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct BaseMapOptions {
    pub inventory: InventoryOptions,
    /// Upper limit; the window's own limit also applies.
    pub max_tokens: u32,
    pub include_tests: bool,
    /// How long a session waits for its map ([`DEFAULT_WAIT`]).
    pub wait: Duration,
}

pub(super) struct BaseMap {
    options: BaseMapOptions,
    /// The session the text was built for, and the text if there is one.
    frozen: Mutex<Option<(Uuid, Option<String>)>>,
}

impl BaseMap {
    pub fn new(options: BaseMapOptions) -> Self {
        Self {
            options,
            frozen: Mutex::new(None),
        }
    }

    pub fn text(&self) -> Option<String> {
        let frozen = self.frozen.lock().unwrap_or_else(|e| e.into_inner());
        frozen.as_ref().and_then(|(_, text)| text.clone())
    }

    /// Go without a map until the next compaction.
    pub fn drop_text(&self) {
        let mut frozen = self.frozen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, text)) = frozen.as_mut() {
            *text = None;
        }
    }

    /// Build the map unless this session already has one, or did without.
    pub async fn prepare(&self, session: Uuid, window: u32, directory: &Path) {
        let known = {
            let frozen = self.frozen.lock().unwrap_or_else(|e| e.into_inner());
            frozen.as_ref().is_some_and(|(of, _)| *of == session)
        };
        if !known {
            self.renew(session, window, directory).await;
        }
    }

    pub async fn renew(&self, session: Uuid, window: u32, directory: &Path) {
        let text = self.build(window, directory).await;
        *self.frozen.lock().unwrap_or_else(|e| e.into_inner()) = Some((session, text));
    }

    async fn build(&self, window: u32, directory: &Path) -> Option<String> {
        let budget = map::base_budget(window)?.min(self.options.max_tokens);
        let root = root::find_root(directory, None).ok()?;
        let request = MapRequest {
            budget,
            include_tests: self.options.include_tests,
            ..Default::default()
        };
        let service = MapService::shared(&root, &self.options.inventory);
        let work = tokio::spawn(async move {
            service
                .map(&request, &StopSignal::within(BUILD_LIMIT))
                .await
        });
        match tokio::time::timeout(self.options.wait, work).await {
            Ok(Ok(Ok(output))) if !output.symbols.is_empty() => Some(output.text),
            Ok(Ok(Err(err))) => {
                tracing::debug!("no base map: {err}");
                None
            }
            Ok(_) => None,
            Err(_) => {
                tracing::debug!("the repo map is not ready: this session starts without one");
                None
            }
        }
    }
}
