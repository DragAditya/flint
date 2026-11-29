//! Read-only access to local browser history and bookmarks.
//!
//! Chromium browsers keep history in a SQLite file that stays locked while the
//! browser runs, and Firefox does the same with `places.sqlite`. Every read here
//! works on a throwaway copy in the temp directory, so Flint never touches the
//! live profile and never needs the browser closed.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OpenFlags};

use crate::indexer::IndexItem;
use crate::matcher;
use crate::models::ResultKind;
use crate::settings::Settings;

/// Chrome counts microseconds from 1601-01-01, Firefox from 1970-01-01.
const CHROME_EPOCH_OFFSET: i64 = 11_644_473_600;

fn fnv(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn chrome_time(raw: i64) -> Option<i64> {
    if raw <= 0 {
        return None;
    }
    Some(raw / 1_000_000 - CHROME_EPOCH_OFFSET)
}

fn unix_micros(raw: i64) -> Option<i64> {
    if raw <= 0 {
        return None;
    }
    Some(raw / 1_000_000)
}

fn domain_of(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() {
        url.to_string()
    } else {
        host.to_string()
    }
}

/// Scheme plus host, with any port. This is the URL a site row opens.
fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https" | "file") {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

fn is_interesting(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("chrome://")
        || lower.starts_with("edge://")
        || lower.starts_with("brave://")
        || lower.starts_with("vivaldi://")
        || lower.starts_with("opera://")
        || lower.starts_with("about:")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("devtools://")
        || lower.starts_with("javascript:")
        || lower.starts_with("data:")
    {
        return false;
    }
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("file://")
}

fn temp_copy(source: &Path, tag: &str, file_name: &str) -> Option<PathBuf> {
    let dir = std::env::temp_dir().join(format!(
        "flint-browser-{}-{}",
        std::process::id(),
        fnv(tag) % 1_000_000
    ));
    fs::create_dir_all(&dir).ok()?;
    let copy = dir.join(file_name);
    fs::copy(source, &copy).ok()?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let side = PathBuf::from(format!("{}{suffix}", source.display()));
        if side.exists() {
            let _ = fs::copy(&side, dir.join(format!("{file_name}{suffix}")));
        }
    }
    Some(copy)
}

fn open_copy(path: &Path, tag: &str) -> Option<(PathBuf, Connection)> {
    let identity = format!("{tag}:{}", path.display());
    let copy = temp_copy(path, &identity, &format!("{}.db", fnv(&identity) % 100_000))?;
    let conn = Connection::open_with_flags(&copy, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(250));
    Some((copy, conn))
}

fn push_history(
    items: &mut Vec<IndexItem>,
    urls: &mut HashSet<String>,
    source: &str,
    title: &str,
    url: &str,
    visits: u32,
    last_visit: Option<i64>,
    is_bookmark: bool,
) {
    if !is_interesting(url) || !urls.insert(url.to_string()) {
        return;
    }
    let title = title.trim();
    let title = if title.is_empty() { url } else { title };
    let domain = domain_of(url);
    let subtitle = if is_bookmark {
        format!("{source} · Bookmark · {domain}")
    } else if visits > 1 {
        format!("{source} · {domain} · {visits} visits")
    } else {
        format!("{source} · {domain}")
    };

    let mut item = IndexItem::new(
        format!("browser:{:x}", fnv(url)),
        title.to_string(),
        subtitle,
        ResultKind::History,
        source,
    );
    item.path = Some(url.to_string());
    item.modified = last_visit;
    item.popularity = visits.max(1);
    item.title_target = matcher::Target::from_text(&item.title);
    item.parent_target = Some(matcher::Target::from_text(&domain));
    item.icon_text = domain
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "↗".into());
    items.push(item);
}

/// One row per website: the visits of every page on a host add up, so a video
/// you watched on YouTube is a YouTube visit, not a separate history entry.
fn collapse_sites(items: &mut Vec<IndexItem>) {
    struct Site {
        source: String,
        domain: String,
        visits: u32,
        last: Option<i64>,
    }

    let mut order: Vec<String> = Vec::new();
    let mut sites: HashMap<String, Site> = HashMap::new();
    let mut keep: Vec<IndexItem> = Vec::new();

    for item in items.drain(..) {
        let eligible = item.kind == ResultKind::History
            && !item.subtitle.contains("· Bookmark ·");
        let origin = item.path.as_deref().and_then(origin_of);
        let Some(origin) = origin.filter(|_| eligible) else {
            keep.push(item);
            continue;
        };

        match sites.get_mut(&origin) {
            Some(site) => {
                site.visits = site.visits.saturating_add(item.popularity.max(1));
                site.last = Some(
                    site.last
                        .unwrap_or(0)
                        .max(item.modified.unwrap_or(0)),
                );
            }
            None => {
                order.push(origin.clone());
                sites.insert(
                    origin.clone(),
                    Site {
                        source: item.source.clone(),
                        domain: domain_of(&origin),
                        visits: item.popularity.max(1),
                        last: item.modified,
                    },
                );
            }
        }
    }

    for origin in order {
        let Some(site) = sites.remove(&origin) else {
            continue;
        };
        let subtitle = if site.visits > 1 {
            format!("{} · {} · {} visits", site.source, site.domain, site.visits)
        } else {
            format!("{} · {}", site.source, site.domain)
        };
        let mut item = IndexItem::new(
            format!("browser:site:{:x}", fnv(&origin)),
            site.domain.clone(),
            subtitle,
            ResultKind::History,
            &site.source,
        );
        item.path = Some(origin);
        item.modified = site.last.filter(|value| *value > 0);
        item.popularity = site.visits;
        item.parent_target = Some(matcher::Target::from_text(&site.domain));
        item.icon_text = site
            .domain
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "↗".into());
        keep.push(item);
    }

    *items = keep;
}

fn chromium_profile_dirs(user_data: &Path) -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    if user_data.join("History").exists() {
        profiles.push(user_data.to_path_buf());
    }
    let Ok(entries) = fs::read_dir(user_data) else {
        return profiles;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() && path.join("History").exists() {
            profiles.push(path);
        }
    }
    profiles
}

fn read_chromium_history(
    db_path: &Path,
    source: &str,
    limit: usize,
    items: &mut Vec<IndexItem>,
    urls: &mut HashSet<String>,
) {
    let Some((copy, conn)) = open_copy(db_path, source) else {
        return;
    };

    let query = "
        SELECT url, title, visit_count, last_visit_time
        FROM urls
        WHERE visit_count > 0
          AND title IS NOT NULL AND title <> ''
          AND url LIKE 'http%'
        ORDER BY last_visit_time DESC
        LIMIT ?1";
    if let Ok(mut statement) = conn.prepare(query) {
        let rows = statement.query_map([limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        });
        if let Ok(rows) = rows {
            for row in rows.flatten() {
                push_history(
                    items,
                    urls,
                    source,
                    &row.1,
                    &row.0,
                    row.2.max(0) as u32,
                    chrome_time(row.3),
                    false,
                );
            }
        }
    }

    drop(conn);
    let _ = fs::remove_dir_all(copy.parent().unwrap_or(Path::new(".")));
}

fn read_chromium_bookmarks(
    path: &Path,
    source: &str,
    limit: usize,
    items: &mut Vec<IndexItem>,
    urls: &mut HashSet<String>,
) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };

    fn walk(
        node: &serde_json::Value,
        out: &mut Vec<(String, String, Option<i64>)>,
        limit: usize,
    ) {
        if out.len() >= limit {
            return;
        }
        if node.get("type").and_then(|v| v.as_str()) == Some("url") {
            if let (Some(url), Some(name)) = (
                node.get("url").and_then(|v| v.as_str()),
                node.get("name").and_then(|v| v.as_str()),
            ) {
                let added = node
                    .get("date_added")
                    .and_then(|v| v.as_str())
                    .and_then(|v| v.parse::<i64>().ok())
                    .and_then(chrome_time);
                out.push((name.to_string(), url.to_string(), added));
            }
        }
        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            for child in children {
                walk(child, out, limit);
            }
        }
    }

    let mut found = Vec::new();
    if let Some(roots) = json.get("roots") {
        if let Some(object) = roots.as_object() {
            for value in object.values() {
                walk(value, &mut found, limit);
            }
        }
    }

    for (title, url, added) in found.into_iter().take(limit) {
        push_history(items, urls, source, &title, &url, 1, added, true);
    }
}

fn chromium_roots() -> Vec<(&'static str, PathBuf)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let mut roots = Vec::new();
    for (name, relative) in [
        ("Chrome", "Google/Chrome/User Data"),
        ("Brave", "BraveSoftware/Brave-Browser/User Data"),
        ("Edge", "Microsoft/Edge/User Data"),
        ("Vivaldi", "Vivaldi/User Data"),
        ("Chromium", "Chromium/User Data"),
        ("Chrome Beta", "Google/Chrome Beta/User Data"),
    ] {
        let root = local.join(relative);
        if root.exists() {
            roots.push((name, root));
        }
    }
    for (name, relative) in [
        ("Opera", "Opera Software/Opera Stable"),
        ("Opera GX", "Opera Software/Opera GX Stable"),
    ] {
        let root = local.join(relative);
        if root.join("History").exists() {
            roots.push((name, root));
        }
    }
    roots
}

fn firefox_profiles() -> Vec<PathBuf> {
    let Some(app_data) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let root = app_data.join("Mozilla").join("Firefox").join("Profiles");
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("places.sqlite").exists())
        .collect()
}

fn read_firefox(
    profile: &Path,
    with_history: bool,
    with_bookmarks: bool,
    limit: usize,
    items: &mut Vec<IndexItem>,
    urls: &mut HashSet<String>,
) {
    let db_path = profile.join("places.sqlite");
    let Some((copy, conn)) = open_copy(&db_path, "firefox") else {
        return;
    };

    if with_history {
        let query = "
        SELECT url, title, visit_count, last_visit_date
        FROM moz_places
        WHERE visit_count > 0
          AND hidden = 0
          AND title IS NOT NULL AND title <> ''
          AND url LIKE 'http%'
        ORDER BY last_visit_date DESC
        LIMIT ?1";
        if let Ok(mut statement) = conn.prepare(query) {
            if let Ok(rows) = statement.query_map([limit as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<i64>>(3)?.unwrap_or(0),
                ))
            }) {
                for row in rows.flatten() {
                    push_history(
                        items,
                        urls,
                        "Firefox",
                        &row.1,
                        &row.0,
                        row.2.max(0) as u32,
                        unix_micros(row.3),
                        false,
                    );
                }
            }
        }
    }

    if with_bookmarks {
        let bookmarks = "
        SELECT b.title, p.url
        FROM moz_bookmarks b
        JOIN moz_places p ON p.id = b.fk
        WHERE b.type = 1 AND p.url IS NOT NULL AND p.url LIKE 'http%'
        LIMIT ?1";
        if let Ok(mut statement) = conn.prepare(bookmarks) {
            if let Ok(rows) = statement.query_map([limit as i64], |row| {
                Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    push_history(
                        items,
                        urls,
                        "Firefox",
                        row.0.as_deref().unwrap_or(""),
                        &row.1,
                        1,
                        None,
                        true,
                    );
                }
            }
        }
    }

    drop(conn);
    let _ = fs::remove_dir_all(copy.parent().unwrap_or(Path::new(".")));
}

// ------------------------------------------------ site artwork

/// Browser profiles already keep the icon of every site they have visited.
/// Reading those local bitmaps gives the rows real artwork without a single
/// network request, which keeps the privacy promise intact.
struct FaviconStore {
    stamp: u64,
    conns: Vec<Connection>,
    cache: HashMap<String, Option<String>>,
}

static FAVICON_STORE: Mutex<Option<FaviconStore>> = Mutex::new(None);
const FAVICON_CACHE_LIMIT: usize = 900;

fn favicon_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for (_, user_data) in chromium_roots() {
        for profile in chromium_profile_dirs(&user_data) {
            let path = profile.join("Favicons");
            if path.exists() {
                paths.push(path);
            }
        }
    }
    paths
}

fn favicon_stamp(paths: &[PathBuf]) -> u64 {
    let mut stamp = 0u64;
    for path in paths {
        let Ok(meta) = fs::metadata(path) else {
            continue;
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        stamp = stamp
            .wrapping_add(fnv(&path.to_string_lossy()))
            .wrapping_add(modified)
            .wrapping_add(meta.len());
    }
    stamp
}

fn favicon_conns(paths: &[PathBuf]) -> Vec<Connection> {
    let mut conns = Vec::new();
    for path in paths {
        // A running browser keeps an exclusive lock on this database, so even a
        // read-only open fails. Copy the file (and its journal) to the temp dir
        // and let SQLite roll the copy back there: a Chromium profile must never
        // be touched, but the throwaway copy is fair game.
        let identity = format!("favicons:{}", path.display());
        let name = format!("{}.db", fnv(&identity) % 100_000);
        let Some(copy) = temp_copy(path, "favicons", &name) else {
            continue;
        };
        if let Ok(conn) = Connection::open(&copy) {
            let _ = conn.busy_timeout(std::time::Duration::from_millis(400));
            // Force journal recovery before the first real lookup.
            let _ = conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
                row.get::<_, i64>(0)
            });
            conns.push(conn);
        }
    }
    conns
}

/// amazon.co.uk and docs.amazon.co.uk both belong to amazon.co.uk.
fn registrable_domain(host: &str) -> Option<String> {
    let labels: Vec<&str> = host.split('.').filter(|part| !part.is_empty()).collect();
    if labels.len() < 2 || labels.iter().all(|part| part.parse::<u8>().is_ok()) {
        return None;
    }
    let secondary = labels[labels.len() - 2];
    let depth = if labels.len() >= 3
        && matches!(secondary, "co" | "com" | "net" | "org" | "gov" | "ac" | "edu")
    {
        3
    } else {
        2
    };
    if labels.len() <= depth {
        return None;
    }
    Some(labels[labels.len() - depth..].join("."))
}

fn query_favicon(conn: &Connection, page: &str, prefix: &str) -> Option<Vec<u8>> {
    let sql = "
        SELECT b.image_data
        FROM icon_mapping m
        JOIN favicon_bitmaps b ON b.icon_id = m.icon_id
        WHERE (m.page_url = ?1 OR m.page_url LIKE ?2)
          AND b.image_data IS NOT NULL
          AND length(b.image_data) > 0
        ORDER BY b.width DESC
        LIMIT 1";
    let mut statement = conn.prepare(sql).ok()?;
    let mut rows = statement.query([page, prefix]).ok()?;
    let row = rows.next().ok()??;
    row.get::<_, Vec<u8>>(0).ok()
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b2 & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn mime_of(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        "image/x-icon"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        "image/png"
    }
}

/// The local favicon for a page, as a data URL. Cached per host.
pub fn favicon(url: &str) -> Option<String> {
    let origin = origin_of(url)?;
    let host = domain_of(url).to_ascii_lowercase();
    let paths = favicon_paths();
    if paths.is_empty() {
        return None;
    }
    let stamp = favicon_stamp(&paths);

    let mut guard = FAVICON_STORE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let stale = guard.as_ref().map(|store| store.stamp != stamp).unwrap_or(true);
    if stale {
        *guard = Some(FaviconStore {
            stamp,
            conns: favicon_conns(&paths),
            cache: HashMap::new(),
        });
    }
    let store = guard.as_mut()?;

    if let Some(hit) = store.cache.get(&host) {
        return hit.clone();
    }

    // Try the page itself first, then its registrable domain, so
    // accounts.youtube.com still wears the YouTube mark.
    let mut candidates = vec![
        (url.to_string(), format!("{origin}/%")),
    ];
    if let Some(base) = registrable_domain(&host) {
        let root = format!("https://{base}");
        candidates.push((format!("{root}/"), format!("{root}/%")));
    }

    let mut found = None;
    'search: for (page, prefix) in &candidates {
        for conn in &store.conns {
            if let Some(bytes) = query_favicon(conn, page, prefix) {
                found = Some(format!(
                    "data:{};base64,{}",
                    mime_of(&bytes),
                    base64(&bytes)
                ));
                break 'search;
            }
        }
    }

    if store.cache.len() > FAVICON_CACHE_LIMIT {
        store.cache.clear();
    }
    store.cache.insert(host, found.clone());
    found
}

/// A browser Flint can both read and launch. The executable is resolved once
/// at first use; a missing file simply drops the option.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstalledBrowser {
    pub key: String,
    pub label: String,
    pub exe: String,
}

fn candidate_exes() -> Vec<(&'static str, &'static str, Vec<String>)> {
    let program_files = std::env::var("ProgramFiles").unwrap_or_default();
    let program_files_x86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let join = |root: &str, rest: &str| {
        if root.is_empty() {
            String::new()
        } else {
            format!("{root}\\{rest}")
        }
    };
    vec![
        (
            "chrome",
            "Chrome",
            vec![
                join(&program_files, "Google\\Chrome\\Application\\chrome.exe"),
                join(&program_files_x86, "Google\\Chrome\\Application\\chrome.exe"),
                join(&local, "Google\\Chrome\\Application\\chrome.exe"),
            ],
        ),
        (
            "brave",
            "Brave",
            vec![
                join(&program_files, "BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
                join(&program_files_x86, "BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
                join(&local, "BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
            ],
        ),
        (
            "edge",
            "Edge",
            vec![
                join(&program_files_x86, "Microsoft\\Edge\\Application\\msedge.exe"),
                join(&program_files, "Microsoft\\Edge\\Application\\msedge.exe"),
            ],
        ),
        (
            "vivaldi",
            "Vivaldi",
            vec![
                join(&local, "Vivaldi\\Application\\vivaldi.exe"),
                join(&program_files, "Vivaldi\\Application\\vivaldi.exe"),
            ],
        ),
        (
            "firefox",
            "Firefox",
            vec![
                join(&program_files, "Mozilla Firefox\\firefox.exe"),
                join(&program_files_x86, "Mozilla Firefox\\firefox.exe"),
            ],
        ),
        (
            "opera",
            "Opera",
            vec![
                join(&local, "Programs\\Opera\\opera.exe"),
                join(&local, "Programs\\Opera launcher.exe"),
            ],
        ),
    ]
}

/// Installed browsers, resolved once per process.
pub fn installed() -> Vec<InstalledBrowser> {
    use std::sync::OnceLock;

    static CACHE: OnceLock<Vec<InstalledBrowser>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            candidate_exes()
                .into_iter()
                .filter_map(|(key, label, candidates)| {
                    let exe = candidates
                        .into_iter()
                        .find(|path| !path.is_empty() && std::path::Path::new(path).exists())?;
                    Some(InstalledBrowser {
                        key: key.to_string(),
                        label: label.to_string(),
                        exe,
                    })
                })
                .collect()
        })
        .clone()
}

/// Every database and bookmark file the provider may read. Returns modification
/// signatures so a refresh only runs when something actually changed.
pub fn signature() -> u64 {
    let mut files: Vec<PathBuf> = Vec::new();
    for (_, user_data) in chromium_roots() {
        for profile in chromium_profile_dirs(&user_data) {
            for name in ["History", "Bookmarks"] {
                let path = profile.join(name);
                if path.exists() {
                    files.push(path);
                }
            }
        }
    }
    for profile in firefox_profiles() {
        files.push(profile.join("places.sqlite"));
    }

    let mut signature = 0u64;
    for path in files {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        signature = signature.wrapping_add(fnv(&path.to_string_lossy()));
        signature = signature.wrapping_add(modified);
        signature = signature.wrapping_add(meta.len());
    }
    signature
}

pub fn detected_browsers() -> Vec<String> {
    let mut names: Vec<String> = chromium_roots()
        .into_iter()
        .filter(|(_, root)| root.exists())
        .map(|(name, _)| name.to_string())
        .collect();
    if !firefox_profiles().is_empty() {
        names.push("Firefox".into());
    }
    names
}

/// Scan every detected browser and return history and bookmark entries.
pub fn scan(settings: &Settings) -> Vec<IndexItem> {
    let mut items = Vec::new();
    if !settings.browser_history && !settings.browser_bookmarks {
        return items;
    }
    let limit = settings.browser_max_entries.clamp(100, 100_000);
    let mut urls: HashSet<String> = HashSet::new();

    for (name, user_data) in chromium_roots() {
        for profile in chromium_profile_dirs(&user_data) {
            let label = match profile.file_name().and_then(|n| n.to_str()) {
                Some("Default") => name.to_string(),
                Some(other) => format!("{name} · {other}"),
                None => name.to_string(),
            };
            if settings.browser_history {
                read_chromium_history(&profile.join("History"), &label, limit, &mut items, &mut urls);
            }
            if settings.browser_bookmarks {
                read_chromium_bookmarks(
                    &profile.join("Bookmarks"),
                    &label,
                    limit,
                    &mut items,
                    &mut urls,
                );
            }
        }
    }

    for profile in firefox_profiles() {
        read_firefox(
            &profile,
            settings.browser_history,
            settings.browser_bookmarks,
            limit,
            &mut items,
            &mut urls,
        );
    }

    if settings.browser_history_scope == "sites" {
        collapse_sites(&mut items);
    }

    // The same page often exists in several profiles under slightly different
    // URLs; collapse identical titles on the same host so the list stays clean.
    items.sort_by(|a, b| {
        b.popularity
            .cmp(&a.popularity)
            .then_with(|| b.modified.unwrap_or(0).cmp(&a.modified.unwrap_or(0)))
    });
    let mut seen_titles: HashSet<String> = HashSet::new();
    items.retain(|item| {
        let key = format!(
            "{}|{}",
            item.icon_text.to_lowercase(),
            item.title.trim().to_lowercase()
        );
        seen_titles.insert(key)
    });

    // Keep the index bounded even when several profiles each return their cap.
    if items.len() > limit * 2 {
        items.sort_by(|a, b| {
            b.popularity
                .cmp(&a.popularity)
                .then_with(|| b.modified.unwrap_or(0).cmp(&a.modified.unwrap_or(0)))
        });
        items.truncate(limit * 2);
    }

    items
}

