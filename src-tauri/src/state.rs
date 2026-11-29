use std::collections::HashMap;
use std::sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::database::{ClipRow, Database, NoteRow, ReminderRow, SnippetRow};
use crate::indexer::IndexItem;
use crate::models::{IndexStatus, ResultKind, SearchResult, UsageEntry};
use crate::settings::Settings;

#[derive(Default)]
pub struct IndexData {
    pub items: Vec<IndexItem>,
    pub ready: bool,
    pub indexing: bool,
    pub last_indexed: Option<i64>,
    pub folders: Vec<String>,
    pub errors: Vec<String>,
    /// Signature of the browser databases the history items came from.
    pub browser_signature: Option<u64>,
}

pub struct IndexStore {
    data: RwLock<IndexData>,
}

impl IndexStore {
    pub fn new() -> Self {
        Self {
            data: RwLock::new(IndexData::default()),
        }
    }

    pub fn read(&self) -> RwLockReadGuard<'_, IndexData> {
        self.data.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, IndexData> {
        self.data.write().unwrap_or_else(|e| e.into_inner())
    }

    pub fn find(&self, id: &str) -> Option<IndexItem> {
        self.read().items.iter().find(|item| item.id == id).cloned()
    }

    pub fn replace(&self, items: Vec<IndexItem>, folders: Vec<String>, errors: Vec<String>) {
        let mut data = self.write();
        data.items = items;
        data.folders = folders;
        data.errors = errors;
        data.ready = true;
        data.indexing = false;
        data.last_indexed = Some(crate::indexer::last_indexed_now());
    }

    pub fn try_start_indexing(&self) -> bool {
        let mut data = self.write();
        if data.indexing {
            return false;
        }
        data.indexing = true;
        true
    }

    pub fn replace_browser(&self, items: Vec<IndexItem>, signature: u64) {
        let mut data = self.write();
        data.items.retain(|item| item.kind != ResultKind::History);
        data.items.extend(items);
        data.browser_signature = Some(signature);
    }

    pub fn set_browser_signature(&self, signature: u64) {
        self.write().browser_signature = Some(signature);
    }

    pub fn browser_signature(&self) -> Option<u64> {
        self.read().browser_signature
    }

    pub fn remove(&self, id: &str) {
        let mut data = self.write();
        data.items.retain(|item| item.id != id);
    }

    pub fn status(&self) -> IndexStatus {
        let data = self.read();
        IndexStatus {
            ready: data.ready,
            indexing: data.indexing,
            count: data.items.len(),
            last_indexed: data.last_indexed,
            folders: data.folders.clone(),
            errors: data.errors.clone(),
        }
    }
}

pub struct AppState {
    pub index: IndexStore,
    pub db: Mutex<Database>,
    pub settings: RwLock<Settings>,
    pub usage: RwLock<HashMap<String, UsageEntry>>,
    /// Rows from the last search that never enter the index (web searches,
    /// aliases, calculator output). Acting on them needs their target, and the
    /// user may click a row the backend did not build directly.
    pub last_results: RwLock<Vec<SearchResult>>,
    /// Local tools are small enough to live in memory and be written through
    /// to SQLite; searching them never touches the index.
    pub clipboard: RwLock<Vec<ClipRow>>,
    pub notes: RwLock<Vec<NoteRow>>,
    pub snippets: RwLock<Vec<SnippetRow>>,
    pub reminders: RwLock<Vec<ReminderRow>>,
    /// Running timers live only for this session: (due epoch, label).
    pub timers: RwLock<Vec<(i64, String)>>,
    /// Set once during setup so background fetches can emit when they land.
    pub app: std::sync::OnceLock<tauri::AppHandle>,
    /// Queries whose online work is already running, so a fast typist does not
    /// start the same request on every keystroke.
    pub online_inflight: Mutex<std::collections::HashSet<String>>,
}

impl AppState {
    pub fn new(db: Database, settings: Settings, usage: HashMap<String, UsageEntry>) -> Self {
        let clipboard = db.load_clipboard(500).unwrap_or_default();
        let notes = db.load_notes().unwrap_or_default();
        let snippets = db.load_snippets().unwrap_or_default();
        let reminders = db.load_reminders().unwrap_or_default();
        Self {
            index: IndexStore::new(),
            db: Mutex::new(db),
            settings: RwLock::new(settings),
            usage: RwLock::new(usage),
            last_results: RwLock::new(Vec::new()),
            clipboard: RwLock::new(clipboard),
            notes: RwLock::new(notes),
            snippets: RwLock::new(snippets),
            reminders: RwLock::new(reminders),
            timers: RwLock::new(Vec::new()),
            app: std::sync::OnceLock::new(),
            online_inflight: Mutex::new(std::collections::HashSet::new()),
        }
    }

    pub fn remember_results(&self, results: &[SearchResult]) {
        let mut cache = self.last_results.write().unwrap_or_else(|e| e.into_inner());
        cache.clear();
        cache.extend_from_slice(results);
    }

    pub fn find_result(&self, id: &str) -> Option<SearchResult> {
        self.last_results
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|row| row.id == id)
            .cloned()
    }
}
