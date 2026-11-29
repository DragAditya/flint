//! Real Windows artwork for the rows.
//!
//! The launcher is only as good as its list, and a list of letter tiles reads as
//! a prototype. The shell already knows how to draw every app, file, folder and
//! shortcut at 48px, so ask it once per path, keep the PNG in memory for the
//! session, and send it to the webview as a data URL.

use std::collections::HashMap;
use std::sync::Mutex;

use windows_icons::{get_icon_base64_by_path_with_size, IconSize};

/// The rows draw icons at 30 CSS pixels; 48 covers 150% display scaling.
const SIZE: IconSize = IconSize::Medium;
const LIMIT: usize = 600;

static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

pub fn data_url(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    // A history or web row carries a URL instead of a file: its artwork is the
    // site favicon the browser already stored locally.
    if path.starts_with("http://") || path.starts_with("https://") {
        return crate::browser::favicon(path);
    }
    let key = path.to_lowercase();
    {
        let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        if let Some(hit) = map.get(&key) {
            return hit.clone();
        }
        if map.len() >= LIMIT {
            map.clear();
        }
    }

    let icon = get_icon_base64_by_path_with_size(path, SIZE)
        .ok()
        .map(|base64| format!("data:image/png;base64,{base64}"));

    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.insert(key, icon.clone());
    icon
}
