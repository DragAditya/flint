use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::Utc;
use walkdir::WalkDir;

use crate::matcher;
use crate::models::ResultKind;
use crate::settings::Settings;

const MAX_FILES: usize = 60_000;

const PALETTE: [&str; 10] = [
    "#7AA2FF", "#6FD3A8", "#E8B45F", "#F07A8E", "#A78BFA", "#5FC9E8", "#F2A06B", "#9BD16F",
    "#D98BE0", "#7FC8C0",
];

#[derive(Debug, Clone)]
pub struct IndexItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub path: Option<String>,
    pub kind: ResultKind,
    pub source: String,
    pub icon_text: String,
    pub icon_color: String,
    pub size: Option<u64>,
    pub modified: Option<i64>,
    pub created: Option<i64>,
    pub ext: Option<String>,
    pub is_dir: bool,
    pub needs_confirmation: bool,
    pub meta: Option<String>,
    /// Visit or download popularity where the provider knows it.
    pub popularity: u32,
    /// Titles and parent folders are normalized once at index time so a
    /// keystroke never re-normalizes thousands of strings.
    pub title_target: matcher::Target,
    pub parent_target: Option<matcher::Target>,
}

impl IndexItem {
    pub(crate) fn new(
        id: String,
        title: String,
        subtitle: String,
        kind: ResultKind,
        source: &str,
    ) -> Self {
        let icon_text = title
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "•".into());
        let icon_color = color_for(&title).to_string();
        let title_target = matcher::Target::from_text(&title);
        Self {
            id,
            title,
            subtitle,
            path: None,
            kind,
            source: source.into(),
            icon_text,
            icon_color,
            size: None,
            modified: None,
            created: None,
            ext: None,
            is_dir: false,
            needs_confirmation: false,
            meta: None,
            popularity: 0,
            title_target,
            parent_target: None,
        }
    }

    /// Rebuilds the pieces an action needs from a result row that was never
    /// part of the index (web search, alias, calculator).
    pub(crate) fn from_result(row: &crate::models::SearchResult) -> Self {
        let mut item = IndexItem::new(
            row.id.clone(),
            row.title.clone(),
            row.subtitle.clone(),
            row.kind.clone(),
            &row.source,
        );
        item.path = row.path.clone();
        item.icon_text = row.icon_text.clone();
        item.icon_color = row.icon_color.clone();
        item
    }

    pub fn parent_target(&self) -> Option<&matcher::Target> {
        self.parent_target.as_ref()
    }
}

/// The last two folder names of an item's path, so a file inside Downloads can
/// still match the word "downloads". Precomputed at index time.
fn parent_target(path: &str) -> Option<matcher::Target> {
    let parent = Path::new(path).parent()?;
    let mut tail: Vec<String> = parent
        .components()
        .rev()
        .take(2)
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect();
    tail.reverse();
    let joined = tail.join(" ");
    let joined = joined.trim();
    if joined.is_empty() {
        None
    } else {
        Some(matcher::Target::from_text(joined))
    }
}

fn color_for(seed: &str) -> &'static str {
    let mut hash: u32 = 2166136261;
    for byte in seed.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    PALETTE[(hash as usize) % PALETTE.len()]
}

fn extension_color(ext: &str) -> &'static str {
    match ext {
        "pdf" => "#F07A8E",
        "doc" | "docx" | "rtf" | "txt" | "md" | "odt" => "#7AA2FF",
        "xls" | "xlsx" | "csv" | "ods" => "#6FD3A8",
        "ppt" | "pptx" | "odp" => "#E8B45F",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "tif" | "tiff" => {
            "#5FC9E8"
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" => "#A78BFA",
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" => "#F2A06B",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "#E8B45F",
        "exe" | "msi" | "bat" | "cmd" | "ps1" => "#9BD16F",
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "java" | "c" | "cpp" | "h" | "go" | "json"
        | "toml" | "yaml" | "yml" | "html" | "css" | "sql" => "#7AA2FF",
        _ => "#98A1AD",
    }
}

fn extension_label(ext: &str) -> String {
    let upper = ext.to_uppercase();
    match ext {
        "jpeg" | "jpg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "tiff" | "tif" => {
            "IMG".into()
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" => "VID".into(),
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" => "AUD".into(),
        "doc" | "docx" | "txt" | "md" | "rtf" | "odt" => "DOC".into(),
        "xls" | "xlsx" | "csv" | "ods" => "XLS".into(),
        "ppt" | "pptx" | "odp" => "PPT".into(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => "ZIP".into(),
        "exe" | "msi" => "EXE".into(),
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "java" | "c" | "cpp" | "h" | "go" | "json"
        | "toml" | "yaml" | "yml" | "html" | "css" | "sql" => "SRC".into(),
        _ => {
            let mut label: String = upper.chars().take(3).collect();
            while label.len() < 3 {
                label.push(' ');
            }
            label
        }
    }
}

fn timestamp(time: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    if entry.file_name().to_string_lossy().starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        if let Ok(meta) = entry.metadata() {
            let attrs = meta.file_attributes();
            if attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                return true;
            }
        }
    }
    false
}

fn is_excluded(path: &Path, exclusions: &[String]) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    exclusions
        .iter()
        .any(|excluded| excluded.eq_ignore_ascii_case(name))
}

fn shortcut_target(path: &Path) -> Option<String> {
    let link = lnk::ShellLink::open(path, lnk::encoding::WINDOWS_1252).ok()?;
    link.link_target()
}

fn scan_start_menu(items: &mut Vec<IndexItem>, seen: &mut HashSet<String>) {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(program_data) = std::env::var("ProgramData") {
        roots.push(
            PathBuf::from(program_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(app_data) = std::env::var("APPDATA") {
        roots.push(
            PathBuf::from(app_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    for root in roots {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(&root)
            .max_depth(4)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_shortcut = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false);
            if !is_shortcut {
                continue;
            }

            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let title = stem.trim();
            if title.is_empty() {
                continue;
            }
            let lower = title.to_lowercase();
            if lower.contains("uninstall")
                || lower.contains("readme")
                || lower.contains("help")
                || lower.contains("website")
            {
                continue;
            }

            let target = shortcut_target(path).unwrap_or_else(|| path.to_string_lossy().into());
            let dedupe = format!("{}|{}", lower, target.to_lowercase());
            if !seen.insert(dedupe) {
                continue;
            }

            let publisher = path
                .parent()
                .filter(|parent| parent != &root)
                .and_then(|parent| parent.file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("Start Menu");

            let mut item = IndexItem::new(
                format!("app:{}", lower.replace(' ', "-")),
                title.to_string(),
                publisher.to_string(),
                ResultKind::App,
                "Start Menu",
            );
            item.path = Some(target);
            items.push(item);
        }
    }
}

struct Builtin {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    target: &'static str,
    confirm: bool,
}

const BUILTINS: &[Builtin] = &[
    Builtin { id: "settings", title: "Settings", subtitle: "Windows Settings", target: "ms-settings:", confirm: false },
    Builtin { id: "control-panel", title: "Control Panel", subtitle: "Classic Windows control panel", target: "control", confirm: false },
    Builtin { id: "task-manager", title: "Task Manager", subtitle: "Processes, performance, startup", target: "taskmgr", confirm: false },
    Builtin { id: "terminal", title: "Windows Terminal", subtitle: "Command line", target: "wt", confirm: false },
    Builtin { id: "powershell", title: "PowerShell", subtitle: "Windows PowerShell", target: "powershell", confirm: false },
    Builtin { id: "cmd", title: "Command Prompt", subtitle: "cmd.exe", target: "cmd", confirm: false },
    Builtin { id: "calculator", title: "Calculator", subtitle: "Windows Calculator", target: "calc", confirm: false },
    Builtin { id: "notepad", title: "Notepad", subtitle: "Plain text editor", target: "notepad", confirm: false },
    Builtin { id: "paint", title: "Paint", subtitle: "Bitmap editor", target: "mspaint", confirm: false },
    Builtin { id: "snipping-tool", title: "Snipping Tool", subtitle: "Capture a region of the screen", target: "snippingtool", confirm: false },
    Builtin { id: "explorer", title: "File Explorer", subtitle: "Browse files and folders", target: "explorer", confirm: false },
    Builtin { id: "downloads", title: "Downloads folder", subtitle: "Open your Downloads folder", target: "shell:Downloads", confirm: false },
    Builtin { id: "recycle-bin", title: "Recycle Bin", subtitle: "Deleted files", target: "shell:RecycleBinFolder", confirm: false },
    Builtin { id: "device-manager", title: "Device Manager", subtitle: "Hardware and drivers", target: "devmgmt.msc", confirm: false },
    Builtin { id: "disk-management", title: "Disk Management", subtitle: "Partitions and volumes", target: "diskmgmt.msc", confirm: false },
    Builtin { id: "services", title: "Services", subtitle: "Background services", target: "services.msc", confirm: false },
    Builtin { id: "event-viewer", title: "Event Viewer", subtitle: "System and application logs", target: "eventvwr.msc", confirm: false },
    Builtin { id: "task-scheduler", title: "Task Scheduler", subtitle: "Scheduled tasks", target: "taskschd.msc", confirm: false },
    Builtin { id: "system-info", title: "System Information", subtitle: "Hardware and OS details", target: "msinfo32", confirm: false },
    Builtin { id: "resource-monitor", title: "Resource Monitor", subtitle: "CPU, memory, disk, network", target: "resmon", confirm: false },
    Builtin { id: "registry", title: "Registry Editor", subtitle: "Advanced: system configuration", target: "regedit", confirm: true },
    Builtin { id: "programs", title: "Installed apps", subtitle: "Programs and Features", target: "appwiz.cpl", confirm: false },
    Builtin { id: "network", title: "Network connections", subtitle: "Adapters and connections", target: "ncpa.cpl", confirm: false },
    Builtin { id: "sound", title: "Sound settings", subtitle: "Output, input, volume", target: "mmsys.cpl", confirm: false },
    Builtin { id: "display", title: "Display settings", subtitle: "Monitors and scaling", target: "ms-settings:display", confirm: false },
    Builtin { id: "bluetooth", title: "Bluetooth settings", subtitle: "Pair devices", target: "ms-settings:bluetooth", confirm: false },
    Builtin { id: "windows-update", title: "Windows Update", subtitle: "Check for updates", target: "ms-settings:windowsupdate", confirm: false },
    Builtin { id: "default-apps", title: "Default apps", subtitle: "File and link handlers", target: "ms-settings:defaultapps", confirm: false },
    Builtin { id: "startup-apps", title: "Startup apps", subtitle: "Manage login startup", target: "ms-settings:startupapps", confirm: false },
    Builtin { id: "lock", title: "Lock this PC", subtitle: "Power", target: "power:lock", confirm: false },
    Builtin { id: "sleep", title: "Sleep", subtitle: "Power", target: "power:sleep", confirm: true },
    Builtin { id: "restart", title: "Restart", subtitle: "Power", target: "power:restart", confirm: true },
    Builtin { id: "shutdown", title: "Shut down", subtitle: "Power", target: "power:shutdown", confirm: true },
    Builtin { id: "signout", title: "Sign out", subtitle: "Power", target: "power:signout", confirm: true },
];

fn builtin_items() -> Vec<IndexItem> {
    BUILTINS
        .iter()
        .map(|builtin| {
            let mut item = IndexItem::new(
                format!("cmd:{}", builtin.id),
                builtin.title.to_string(),
                builtin.subtitle.to_string(),
                ResultKind::Command,
                "Built-in",
            );
            item.path = Some(builtin.target.to_string());
            item.needs_confirmation = builtin.confirm;
            item
        })
        .collect()
}

pub fn known_folders(settings: &Settings) -> Vec<(String, PathBuf)> {
    let mut folders = Vec::new();
    let candidates: [(&str, Option<PathBuf>); 6] = [
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Downloads", dirs::download_dir()),
        ("Pictures", dirs::picture_dir()),
        ("Music", dirs::audio_dir()),
        ("Videos", dirs::video_dir()),
    ];
    for (name, path) in candidates {
        if let Some(path) = path {
            if path.exists()
                && settings
                    .indexed_folders
                    .iter()
                    .any(|folder| folder.eq_ignore_ascii_case(name))
            {
                folders.push((name.to_string(), path));
            }
        }
    }
    folders
}

fn scan_files(settings: &Settings, items: &mut Vec<IndexItem>, seen: &mut HashSet<String>, errors: &mut Vec<String>) {
    if !settings.file_index_enabled {
        return;
    }
    let folders = known_folders(settings);
    let mut added = 0usize;

    for (_, root) in &folders {
        let walker = WalkDir::new(root)
            .max_depth(settings.max_depth.max(1))
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                if is_excluded(entry.path(), &settings.exclusions) {
                    return false;
                }
                if !settings.show_hidden && is_hidden(entry) {
                    return false;
                }
                true
            });

        for entry in walker.filter_map(Result::ok) {
            if entry.depth() == 0 {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            if !is_dir && !meta.is_file() {
                continue;
            }

            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('~') || name.starts_with('$') {
                continue;
            }
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }

            let ext = if is_dir {
                None
            } else {
                path.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
            };

            let key = path.to_string_lossy().to_lowercase();
            if !seen.insert(format!("file|{key}")) {
                continue;
            }

            let parent = path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let mut item = IndexItem::new(
                format!("file:{key}"),
                name.to_string(),
                parent.clone(),
                if is_dir { ResultKind::Folder } else { ResultKind::File },
                if is_dir { "Folder" } else { "File" },
            );
            item.path = Some(path.to_string_lossy().to_string());
            item.size = if is_dir { None } else { Some(meta.len()) };
            item.modified = timestamp(meta.modified());
            item.created = timestamp(meta.created());
            item.ext = ext.clone();
            item.is_dir = is_dir;
            item.icon_color = if is_dir {
                "#7AA2FF".to_string()
            } else {
                extension_color(ext.as_deref().unwrap_or("")).to_string()
            };
            item.icon_text = if is_dir {
                "DIR".into()
            } else {
                extension_label(ext.as_deref().unwrap_or(""))
            };
            item.meta = Some(if is_dir {
                "Folder".into()
            } else {
                format_size(meta.len())
            });
            items.push(item);

            added += 1;
            if added >= MAX_FILES {
                errors.push(format!(
                    "Index stopped at {MAX_FILES} items. Narrow your indexed folders or depth to cover everything."
                ));
                return;
            }
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub struct BuildOutput {
    pub items: Vec<IndexItem>,
    pub folders: Vec<String>,
    pub errors: Vec<String>,
}

pub fn build(settings: &Settings) -> BuildOutput {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut errors = Vec::new();

    scan_start_menu(&mut items, &mut seen);
    items.extend(builtin_items());
    scan_files(settings, &mut items, &mut seen, &mut errors);
    items.extend(crate::browser::scan(settings));

    let folders = known_folders(settings)
        .into_iter()
        .map(|(name, path)| format!("{name} · {}", path.to_string_lossy()))
        .collect();

    items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    items.dedup_by(|a, b| a.id == b.id);

    for item in items.iter_mut() {
        if item.parent_target.is_none() {
            item.parent_target = item.path.as_deref().and_then(parent_target);
        }
    }

    BuildOutput {
        items,
        folders,
        errors,
    }
}

pub fn last_indexed_now() -> i64 {
    Utc::now().timestamp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_present_and_unique() {
        let items = builtin_items();
        assert!(items.len() > 20);
        let mut ids = HashSet::new();
        for item in &items {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
        }
    }

    #[test]
    fn size_formatting_is_readable() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn extension_labels_are_stable() {
        assert_eq!(extension_label("pdf"), "PDF");
        assert_eq!(extension_label("png"), "IMG");
        assert_eq!(extension_label("rs"), "SRC");
    }
}
