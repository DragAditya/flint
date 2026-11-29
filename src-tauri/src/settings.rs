use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Alias {
    pub keyword: String,
    pub name: String,
    pub url_template: String,
    pub enabled: bool,
}

impl Default for Alias {
    fn default() -> Self {
        Self {
            keyword: String::new(),
            name: String::new(),
            url_template: String::new(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RankingSettings {
    pub learning_enabled: bool,
    pub frequency_weight: f32,
    pub recency_weight: f32,
    pub half_life_days: f32,
    pub pin_boost: i32,
    pub category_boost: bool,
}

impl Default for RankingSettings {
    fn default() -> Self {
        Self {
            learning_enabled: true,
            frequency_weight: 1.0,
            recency_weight: 1.0,
            half_life_days: 30.0,
            pin_boost: 300,
            category_boost: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderSettings {
    pub apps: bool,
    pub files: bool,
    pub commands: bool,
    pub web: bool,
    pub calculator: bool,
    pub browser: bool,
    pub apps_weight: f32,
    pub files_weight: f32,
    pub commands_weight: f32,
    pub web_weight: f32,
    pub calculator_weight: f32,
    pub browser_weight: f32,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            apps: true,
            files: true,
            commands: true,
            web: true,
            calculator: true,
            browser: true,
            apps_weight: 1.0,
            files_weight: 1.0,
            commands_weight: 1.0,
            web_weight: 1.0,
            calculator_weight: 1.0,
            browser_weight: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutSettings {
    pub close: String,
    pub next: String,
    pub prev: String,
    pub actions: String,
    pub settings: String,
    pub history: String,
    pub copy_path: String,
    pub reveal: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            close: "Escape".into(),
            next: "ArrowDown".into(),
            prev: "ArrowUp".into(),
            actions: "Tab".into(),
            settings: "Ctrl+,".into(),
            history: "Ctrl+H".into(),
            copy_path: "Ctrl+C".into(),
            reveal: "Ctrl+Enter".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub hotkey: String,
    pub launch_at_login: bool,
    pub start_hidden: bool,
    pub hide_on_blur: bool,
    pub close_behavior: String,
    pub show_tray: bool,
    pub onboarding_done: bool,
    pub theme: String,
    pub accent: String,
    pub opacity: f32,
    pub density: String,
    pub font_size: u32,
    pub icon_size: u32,
    pub show_descriptions: bool,
    pub corner_radius: u32,
    pub motion: String,
    /// bubble | rise | fade | none
    pub reveal: String,
    pub reveal_ms: u32,
    /// soft | strong | none
    pub window_shadow: String,
    pub result_limit: usize,
    pub debounce_ms: u64,
    pub search_engine: String,
    /// When off, a query with no local match stays local instead of offering a
    /// Google row. Explicit aliases, URLs, and !engine still search the web.
    pub web_fallback: bool,
    pub fuzzy_threshold: f32,
    pub typo_tolerance: bool,
    pub show_hidden: bool,
    pub history_enabled: bool,
    pub history_retention_days: u32,
    pub private_mode: bool,
    pub file_index_enabled: bool,
    pub indexed_folders: Vec<String>,
    pub exclusions: Vec<String>,
    pub max_depth: usize,
    pub browser_history: bool,
    pub browser_bookmarks: bool,
    pub browser_max_entries: usize,
    /// "pages" keeps every visited URL; "sites" keeps one row per website.
    pub browser_history_scope: String,
    /// center | top | remember
    pub window_position: String,
    pub last_x: i32,
    pub last_y: i32,
    /// Master switch for the features that call a public API.
    pub online_answers: bool,
    /// One HTTPS check for a newer release at launch. Not telemetry.
    pub check_updates: bool,
    pub search_suggestions: bool,
    pub clipboard_history: bool,
    pub clipboard_max_entries: usize,
    pub selection_hotkey: String,
    pub ranking: RankingSettings,
    pub providers: ProviderSettings,
    pub shortcuts: ShortcutSettings,
    pub aliases: Vec<Alias>,
    /// Built-in aliases the user removed, kept so they stay gone.
    pub removed_aliases: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            hotkey: "Alt+Space".into(),
            launch_at_login: false,
            start_hidden: true,
            hide_on_blur: true,
            close_behavior: "hide".into(),
            show_tray: true,
            onboarding_done: false,
            theme: "dark".into(),
            accent: "#7AA2FF".into(),
            opacity: 0.97,
            density: "comfortable".into(),
            font_size: 14,
            icon_size: 28,
            show_descriptions: true,
            corner_radius: 14,
            motion: "full".into(),
            reveal: "bubble".into(),
            reveal_ms: 190,
            window_shadow: "soft".into(),
            result_limit: 40,
            debounce_ms: 50,
            search_engine: "google".into(),
            web_fallback: true,
            fuzzy_threshold: 0.35,
            typo_tolerance: true,
            show_hidden: false,
            history_enabled: true,
            history_retention_days: 90,
            private_mode: false,
            file_index_enabled: true,
            indexed_folders: vec![
                "desktop".into(),
                "documents".into(),
                "downloads".into(),
                "pictures".into(),
                "music".into(),
                "videos".into(),
            ],
            exclusions: vec![
                "node_modules".into(),
                ".git".into(),
                "target".into(),
                "AppData".into(),
                "Windows".into(),
                "Program Files".into(),
                "Program Files (x86)".into(),
                "$Recycle.Bin".into(),
                "System Volume Information".into(),
            ],
            max_depth: 6,
            browser_history: true,
            browser_bookmarks: true,
            browser_max_entries: 15_000,
            browser_history_scope: "sites".into(),
            window_position: "center".into(),
            last_x: 0,
            last_y: 0,
            online_answers: false,
            check_updates: true,
            search_suggestions: false,
            clipboard_history: true,
            clipboard_max_entries: 200,
            selection_hotkey: "Ctrl+Alt+Space".into(),
            ranking: RankingSettings::default(),
            providers: ProviderSettings::default(),
            shortcuts: ShortcutSettings::default(),
            aliases: default_aliases(),
            removed_aliases: Vec::new(),
        }
    }
}

pub fn default_aliases() -> Vec<Alias> {
    const BUILTIN: &[(&str, &str, &str)] = &[
        ("g", "Google", "https://www.google.com/search?q={query}"),
        ("yt", "YouTube", "https://www.youtube.com/results?search_query={query}"),
        ("ytm", "YouTube Music", "https://music.youtube.com/search?q={query}"),
        ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search={query}"),
        ("gh", "GitHub", "https://github.com/search?q={query}&type=repositories"),
        ("so", "Stack Overflow", "https://stackoverflow.com/search?q={query}"),
        ("mdn", "MDN Web Docs", "https://developer.mozilla.org/en-US/search?q={query}"),
        ("r", "Reddit", "https://www.reddit.com/search/?q={query}"),
        ("am", "Amazon", "https://www.amazon.com/s?k={query}"),
        ("maps", "Google Maps", "https://www.google.com/maps/search/{query}"),
        ("img", "Google Images", "https://www.google.com/search?tbm=isch&q={query}"),
        ("news", "Google News", "https://news.google.com/search?q={query}"),
        ("scholar", "Google Scholar", "https://scholar.google.com/scholar?q={query}"),
        ("tr", "Google Translate", "https://translate.google.com/?text={query}"),
        ("flights", "Google Flights", "https://www.google.com/travel/flights?q={query}"),
        ("wx", "Weather", "https://www.google.com/search?q=weather+{query}"),
        ("bing", "Bing", "https://www.bing.com/search?q={query}"),
        ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={query}"),
        ("brave", "Brave Search", "https://search.brave.com/search?q={query}"),
        ("sp", "Startpage", "https://www.startpage.com/sp/search?query={query}"),
        ("npm", "npm", "https://www.npmjs.com/search?q={query}"),
        ("crates", "crates.io", "https://crates.io/search?q={query}"),
        ("pypi", "PyPI", "https://pypi.org/search/?q={query}"),
        ("docker", "Docker Hub", "https://hub.docker.com/search?q={query}"),
        ("hn", "Hacker News", "https://hn.algolia.com/?q={query}"),
        ("x", "X", "https://x.com/search?q={query}"),
        ("li", "LinkedIn", "https://www.linkedin.com/search/results/all/?keywords={query}"),
        ("ig", "Instagram", "https://www.instagram.com/explore/tags/{query}/"),
        ("fb", "Facebook", "https://www.facebook.com/search/top?q={query}"),
        ("tt", "TikTok", "https://www.tiktok.com/search?q={query}"),
        ("spotify", "Spotify", "https://open.spotify.com/search/{query}"),
        ("nf", "Netflix", "https://www.netflix.com/search?q={query}"),
        ("twitch", "Twitch", "https://www.twitch.tv/search?term={query}"),
        ("imdb", "IMDb", "https://www.imdb.com/find/?q={query}"),
        ("steam", "Steam", "https://store.steampowered.com/search/?term={query}"),
        ("ebay", "eBay", "https://www.ebay.com/sch/i.html?_nkw={query}"),
        ("ali", "AliExpress", "https://www.aliexpress.com/wholesale?SearchText={query}"),
        ("walmart", "Walmart", "https://www.walmart.com/search?q={query}"),
        ("archive", "Internet Archive", "https://archive.org/search?query={query}"),
        ("unsplash", "Unsplash", "https://unsplash.com/s/photos/{query}"),
        ("pexels", "Pexels", "https://www.pexels.com/search/{query}/"),
        ("hf", "Hugging Face", "https://huggingface.co/models?search={query}"),
        ("kaggle", "Kaggle", "https://www.kaggle.com/search?q={query}"),
        ("arxiv", "arXiv", "https://arxiv.org/search/?query={query}&searchtype=all"),
        ("pubmed", "PubMed", "https://pubmed.ncbi.nlm.nih.gov/?term={query}"),
        ("wolfram", "Wolfram Alpha", "https://www.wolframalpha.com/input?i={query}"),
        ("ud", "Urban Dictionary", "https://www.urbandictionary.com/define.php?term={query}"),
        ("dict", "Dictionary.com", "https://www.dictionary.com/browse/{query}"),
        ("thes", "Thesaurus.com", "https://www.thesaurus.com/browse/{query}"),
        ("giphy", "Giphy", "https://giphy.com/search/{query}"),
        ("drive", "Google Drive", "https://drive.google.com/drive/search?q={query}"),
        ("mail", "Gmail", "https://mail.google.com/mail/u/0/#search/{query}"),
        ("chatgpt", "ChatGPT", "https://chatgpt.com/?q={query}"),
        ("claude", "Claude", "https://claude.ai/new?q={query}"),
        ("pplx", "Perplexity", "https://www.perplexity.ai/search?q={query}"),
        ("booking", "Booking.com", "https://www.booking.com/searchresults.html?ss={query}"),
        ("airbnb", "Airbnb", "https://www.airbnb.com/s/{query}"),
        ("yelp", "Yelp", "https://www.yelp.com/search?find_desc={query}"),
        ("indeed", "Indeed", "https://www.indeed.com/jobs?q={query}"),
        ("glassdoor", "Glassdoor", "https://www.glassdoor.com/Job/jobs.htm?sc.keyword={query}"),
        ("ph", "Product Hunt", "https://www.producthunt.com/search?q={query}"),
        ("dev", "Dev.to", "https://dev.to/search?q={query}"),
        ("medium", "Medium", "https://medium.com/search?q={query}"),
        ("substack", "Substack", "https://substack.com/search/{query}"),
        ("bsky", "Bluesky", "https://bsky.app/search?q={query}"),
        ("figma", "Figma Community", "https://www.figma.com/community/search?query={query}"),
        ("dribbble", "Dribbble", "https://dribbble.com/search/{query}"),
        ("behance", "Behance", "https://www.behance.net/search/projects?search={query}"),
        ("fonts", "Google Fonts", "https://fonts.google.com/?query={query}"),
        ("canva", "Canva", "https://www.canva.com/search?q={query}"),
    ];

    BUILTIN
        .iter()
        .map(|(keyword, name, url_template)| Alias {
            keyword: (*keyword).into(),
            name: (*name).into(),
            url_template: (*url_template).into(),
            enabled: true,
        })
        .collect()
}

/// Adds aliases introduced by a newer build without touching the user's own
/// edits or removals. Removals are remembered by name, so a built-in the user
/// deleted does not come back on every launch.
pub fn merge_builtin_aliases(settings: &mut Settings) {
    let existing: std::collections::HashSet<String> = settings
        .aliases
        .iter()
        .map(|alias| alias.keyword.to_lowercase())
        .collect();
    let removed: std::collections::HashSet<String> = settings
        .removed_aliases
        .iter()
        .map(|keyword| keyword.to_lowercase())
        .collect();

    for alias in default_aliases() {
        let keyword = alias.keyword.to_lowercase();
        if existing.contains(&keyword) || removed.contains(&keyword) {
            continue;
        }
        settings.aliases.push(alias);
    }
}

pub fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| {
            dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Flint")
        })
}

/// The app was called ULTRA before it shipped as Flint. Carry the previous
/// install's settings and history across once, so a rename is not data loss.
pub fn migrate_legacy_data(app: &AppHandle) {
    let Some(local) = dirs::data_local_dir() else {
        return;
    };
    let old_dir = local.join("dev.ultra.search");
    if !old_dir.is_dir() {
        return;
    }
    let new_dir = data_dir(app);
    if fs::create_dir_all(&new_dir).is_err() {
        return;
    }
    let pairs = [
        ("settings.json", "settings.json"),
        ("flint.db", "flint.db"),
        ("ultra.db", "flint.db"),
        ("ultra.db-wal", "flint.db-wal"),
        ("ultra.db-shm", "flint.db-shm"),
        ("ultra.log", "flint.log"),
    ];
    for (from, to) in pairs {
        let source = old_dir.join(from);
        let target = new_dir.join(to);
        if source.is_file() && !target.exists() {
            let _ = fs::copy(&source, &target);
        }
    }
}

pub fn settings_path(app: &AppHandle) -> PathBuf {
    data_dir(app).join("settings.json")
}

pub fn load(app: &AppHandle) -> Settings {
    let path = settings_path(app);
    match fs::read_to_string(&path) {
        Ok(contents) => match serde_json::from_str::<Settings>(&contents) {
            Ok(mut settings) => {
                merge_builtin_aliases(&mut settings);
                settings
            }
            Err(error) => {
                eprintln!("Flint: could not parse settings: {error}");
                Settings::default()
            }
        },
        Err(_) => Settings::default(),
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let dir = data_dir(app);
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create data directory: {e}"))?;
    let path = dir.join("settings.json");
    let temp = dir.join("settings.json.tmp");
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Could not serialize settings: {e}"))?;
    fs::write(&temp, json).map_err(|e| format!("Could not write settings: {e}"))?;
    fs::rename(&temp, &path).map_err(|e| format!("Could not replace settings: {e}"))?;
    Ok(())
}

pub fn parse_shortcut(value: &str) -> Result<Shortcut, String> {
    let mut modifiers = Modifiers::empty();
    let mut code: Option<Code> = None;

    for raw in value.split('+') {
        let part = raw.trim().to_lowercase();
        if part.is_empty() {
            continue;
        }
        match part.as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "super" | "meta" | "win" => modifiers |= Modifiers::SUPER,
            key => {
                code = Some(parse_code(key)?);
            }
        }
    }

    let code = code.ok_or_else(|| format!("No key in shortcut: {value}"))?;
    if modifiers.is_empty() {
        return Err("A global shortcut needs Ctrl, Alt, Shift, or Win".into());
    }
    Ok(Shortcut::new(Some(modifiers), code))
}

fn parse_code(key: &str) -> Result<Code, String> {
    let code = match key {
        "space" => Code::Space,
        "enter" | "return" => Code::Enter,
        "escape" | "esc" => Code::Escape,
        "tab" => Code::Tab,
        "arrowup" | "up" => Code::ArrowUp,
        "arrowdown" | "down" => Code::ArrowDown,
        "arrowleft" | "left" => Code::ArrowLeft,
        "arrowright" | "right" => Code::ArrowRight,
        "comma" | "," => Code::Comma,
        "period" | "." => Code::Period,
        "slash" | "/" => Code::Slash,
        "backslash" | "\\" => Code::Backslash,
        "backquote" | "`" => Code::Backquote,
        "minus" | "-" => Code::Minus,
        "equal" | "=" => Code::Equal,
        "semicolon" | ";" => Code::Semicolon,
        "quote" | "'" => Code::Quote,
        "bracketleft" | "[" => Code::BracketLeft,
        "bracketright" | "]" => Code::BracketRight,
        "insert" => Code::Insert,
        "delete" => Code::Delete,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        "printscreen" => Code::PrintScreen,
        "pause" => Code::Pause,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        single if single.len() == 1 => {
            let c = single.chars().next().unwrap();
            match c {
                'a'..='z' => match c {
                    'a' => Code::KeyA,
                    'b' => Code::KeyB,
                    'c' => Code::KeyC,
                    'd' => Code::KeyD,
                    'e' => Code::KeyE,
                    'f' => Code::KeyF,
                    'g' => Code::KeyG,
                    'h' => Code::KeyH,
                    'i' => Code::KeyI,
                    'j' => Code::KeyJ,
                    'k' => Code::KeyK,
                    'l' => Code::KeyL,
                    'm' => Code::KeyM,
                    'n' => Code::KeyN,
                    'o' => Code::KeyO,
                    'p' => Code::KeyP,
                    'q' => Code::KeyQ,
                    'r' => Code::KeyR,
                    's' => Code::KeyS,
                    't' => Code::KeyT,
                    'u' => Code::KeyU,
                    'v' => Code::KeyV,
                    'w' => Code::KeyW,
                    'x' => Code::KeyX,
                    'y' => Code::KeyY,
                    'z' => Code::KeyZ,
                    _ => unreachable!(),
                },
                '0'..='9' => match c {
                    '0' => Code::Digit0,
                    '1' => Code::Digit1,
                    '2' => Code::Digit2,
                    '3' => Code::Digit3,
                    '4' => Code::Digit4,
                    '5' => Code::Digit5,
                    '6' => Code::Digit6,
                    '7' => Code::Digit7,
                    '8' => Code::Digit8,
                    '9' => Code::Digit9,
                    _ => unreachable!(),
                },
                _ => return Err(format!("Unknown key: {key}")),
            }
        }
        _ => return Err(format!("Unknown key: {key}")),
    };
    Ok(code)
}

pub fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut = parse_shortcut(hotkey)?;
    app.global_shortcut()
        .unregister_all()
        .map_err(|e| format!("Could not clear old shortcut: {e}"))?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| format!("Could not register {hotkey}: {e}"))?;
    Ok(())
}

/// Registers the launcher hotkey and the selection hotkey together, because
/// the global-shortcut plugin requires clearing every binding first.
/// A one-line breadcrumb for things that fail outside the UI, so a shortcut
/// that Windows refuses is diagnosable instead of silently missing.
pub fn log_line(app: &AppHandle, message: &str) {
    let dir = data_dir(app);
    let _ = fs::create_dir_all(&dir);
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("flint.log"))
    {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(file, "{stamp} {message}");
    }
}

pub fn register_all(
    app: &AppHandle,
    hotkey: &str,
    selection: &str,
) -> (String, Option<String>, String) {
    let _ = app.global_shortcut().unregister_all();

    let mut effective = hotkey.to_string();
    let mut warning = None;
    if let Err(error) = parse_shortcut(hotkey)
        .and_then(|parsed| app.global_shortcut().register(parsed).map_err(|e| e.to_string()))
    {
        log_line(app, &format!("hotkey {hotkey} failed: {error}"));
        let fallback = "Alt+Space";
        if hotkey != fallback
            && parse_shortcut(fallback)
                .and_then(|parsed| app.global_shortcut().register(parsed).map_err(|e| e.to_string()))
                .is_ok()
        {
            effective = fallback.to_string();
            warning = Some(format!(
                "{hotkey} is already used by another app. Flint is using {fallback} instead."
            ));
        } else {
            warning = Some(format!(
                "Could not register {hotkey}. Choose a different shortcut in Settings."
            ));
        }
    }

    // Windows (and whichever utility already claimed Ctrl+Alt+Space) can refuse
    // a combination. Try a short list of sensible neighbours before giving up.
    let candidates: Vec<String> = if selection.trim().is_empty() {
        Vec::new()
    } else {
        let mut list = vec![selection.to_string()];
        for fallback in ["Ctrl+Shift+Space", "Ctrl+Alt+Backslash"] {
            if fallback != selection {
                list.push(fallback.to_string());
            }
        }
        list
    };

    let mut effective_selection = String::new();
    let mut selection_blocked = None;
    for candidate in &candidates {
        match parse_shortcut(candidate)
            .and_then(|parsed| app.global_shortcut().register(parsed).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                effective_selection = candidate.clone();
                if candidate != selection {
                    selection_blocked = Some(format!(
                        "{selection} is already used by another app. Selected-text search is on {candidate} instead."
                    ));
                }
                break;
            }
            Err(error) => {
                log_line(app, &format!("selection hotkey {candidate} failed: {error}"));
            }
        }
    }
    if effective_selection.is_empty() && !selection.trim().is_empty() {
        selection_blocked = Some(
            "Could not register a shortcut for selected-text search. Pick another combination in Settings."
                .to_string(),
        );
    }
    if let Some(message) = selection_blocked {
        warning = Some(match warning {
            Some(existing) => format!("{existing} {message}"),
            None => message,
        });
    }

    (effective, warning, effective_selection)
}

pub fn register_hotkey_with_fallback(app: &AppHandle, hotkey: &str) -> (String, Option<String>) {
    if register_hotkey(app, hotkey).is_ok() {
        return (hotkey.to_string(), None);
    }

    let fallback = "Alt+Space";
    if hotkey != fallback && register_hotkey(app, fallback).is_ok() {
        return (
            fallback.to_string(),
            Some(format!(
                "{hotkey} is already used by another app. Flint is using {fallback} instead."
            )),
        );
    }

    (
        hotkey.to_string(),
        Some(format!(
            "Could not register {hotkey}. Choose a different shortcut in Settings."
        )),
    )
}
