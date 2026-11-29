use std::collections::{HashMap, HashSet};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::actions;
use crate::indexer::{self, IndexItem};
use crate::matcher;
use crate::database::ClipRow;
use crate::models::{
    ActionDescriptor, ActionResult, AppInfo, HistoryEntry, IndexStatus, RecentQuery, ResultKind,
    SearchResponse, SearchResult, UsageEntry,
};
use crate::query::{self, ParsedQuery};
use crate::settings::{self, ProviderSettings, RankingSettings, Settings};
use crate::state::AppState;

fn provider_enabled(kind: &ResultKind, providers: &ProviderSettings) -> bool {
    match kind {
        ResultKind::App => providers.apps,
        ResultKind::File | ResultKind::Folder => providers.files,
        ResultKind::Command => providers.commands,
        ResultKind::Web | ResultKind::Alias => providers.web,
        ResultKind::Calculator => providers.calculator,
        ResultKind::History => providers.browser,
        // Local tools are governed by their own switches, not the provider list.
        ResultKind::Clipboard => true,
        ResultKind::Note | ResultKind::Snippet | ResultKind::Emoji => true,
        ResultKind::Answer | ResultKind::Suggestion | ResultKind::Reminder => true,
    }
}

fn provider_weight(kind: &ResultKind, providers: &ProviderSettings) -> f32 {
    let weight = match kind {
        ResultKind::App => providers.apps_weight,
        ResultKind::File | ResultKind::Folder => providers.files_weight,
        ResultKind::Command => providers.commands_weight,
        ResultKind::Web | ResultKind::Alias => providers.web_weight,
        ResultKind::Calculator => providers.calculator_weight,
        ResultKind::History => providers.browser_weight,
        ResultKind::Clipboard
        | ResultKind::Note
        | ResultKind::Snippet
        | ResultKind::Emoji
        | ResultKind::Answer
        | ResultKind::Suggestion
        | ResultKind::Reminder => 1.0,
    };
    weight.clamp(0.1, 3.0)
}

fn usage_boost(
    usage: &HashMap<String, UsageEntry>,
    id: &str,
    ranking: &RankingSettings,
) -> (i32, bool) {
    let Some(entry) = usage.get(id) else {
        return (0, false);
    };

    let mut boost = 0;
    if ranking.learning_enabled {
        let frequency = ((1.0 + entry.count as f32).ln() * 55.0 * ranking.frequency_weight) as i32;
        let age_days =
            ((chrono::Utc::now().timestamp() - entry.last_used).max(0) as f32) / 86_400.0;
        let recency = (70.0
            * (-age_days / ranking.half_life_days.max(1.0)).exp()
            * ranking.recency_weight) as i32;
        boost += frequency + recency;
    }
    if entry.pinned {
        boost += ranking.pin_boost;
    }
    (boost, entry.pinned)
}

fn passes_filters(item: &IndexItem, parsed: &ParsedQuery) -> bool {
    if parsed.file_only {
        match item.kind {
            ResultKind::File | ResultKind::Folder => {}
            _ => return false,
        }
    }

    if !parsed.ext.is_empty() {
        if item.kind == ResultKind::Folder {
            return false;
        }
        let Some(ext) = item.ext.as_deref() else {
            return false;
        };
        if !parsed.ext.iter().any(|wanted| wanted == ext) {
            return false;
        }
    }

    if parsed.kinds.iter().any(|kind| kind == "folder") && item.kind != ResultKind::Folder {
        return false;
    }

    if let Some(size) = &parsed.size {
        let Some(bytes) = item.size else {
            return false;
        };
        if let Some(min) = size.min {
            if bytes < min {
                return false;
            }
        }
        if let Some(max) = size.max {
            if bytes > max {
                return false;
            }
        }
    }

    for (filter, timestamp) in [
        (&parsed.modified, item.modified),
        (&parsed.created, item.created),
    ] {
        if let Some(filter) = filter {
            let Some(timestamp) = timestamp else {
                return false;
            };
            if let Some(after) = filter.after {
                if timestamp < after {
                    return false;
                }
            }
            if let Some(before) = filter.before {
                if timestamp >= before {
                    return false;
                }
            }
        }
    }

    if let Some(name) = &parsed.name {
        if !item
            .title
            .to_lowercase()
            .contains(&name.to_lowercase())
        {
            return false;
        }
    }

    if let Some(path) = &parsed.path {
        let Some(item_path) = item.path.as_deref() else {
            return false;
        };
        if !item_path.to_lowercase().contains(&path.to_lowercase()) {
            return false;
        }
    }

    true
}

fn score_item(
    query: &matcher::Query,
    item: &IndexItem,
    typo_tolerance: bool,
    min_weak: i32,
) -> Option<(i32, String)> {
    if let Some(score) = matcher::score_target(query, &item.title_target, typo_tolerance) {
        let weak = matches!(score.reason, "fuzzy" | "typo");
        if !weak || score.score >= min_weak {
            return Some((score.score, score.reason.to_string()));
        }
    }

    if let Some(target) = item.parent_target() {
        if let Some(score) = matcher::score_target(query, target, typo_tolerance) {
            let weak = matches!(score.reason, "fuzzy" | "typo");
            if !weak || score.score >= min_weak {
                return Some(((score.score as f32 * 0.68) as i32, "path".to_string()));
            }
        }
    }

    None
}

fn scope_allows(only: &[String], kind: &ResultKind) -> bool {
    if only.is_empty() {
        return true;
    }
    only.iter().any(|scope| match scope.as_str() {
        "web" => matches!(kind, ResultKind::Web | ResultKind::Alias),
        "apps" => *kind == ResultKind::App,
        "files" => matches!(kind, ResultKind::File | ResultKind::Folder),
        "folders" => *kind == ResultKind::Folder,
        "commands" => *kind == ResultKind::Command,
        "history" => *kind == ResultKind::History,
        _ => false,
    })
}

/// Browsers record how often a page was visited, so a page you open daily can
/// outrank a page you opened once even with an identical title.
fn history_boost(item: &IndexItem) -> i32 {
    if item.kind != ResultKind::History {
        return 0;
    }
    let visits = item.popularity as f32;
    let frequency = ((1.0 + visits).ln() * 16.0) as i32;
    let age_days = ((chrono::Utc::now().timestamp() - item.modified.unwrap_or(0)).max(0) as f32)
        / 86_400.0;
    let recency = (34.0 * (-age_days / 45.0).exp()) as i32;
    // Capped so a heavily visited page cannot outrank an app the user named.
    (frequency + recency).min(55)
}

fn to_result(
    item: &IndexItem,
    score: i32,
    reason: &str,
    settings: &Settings,
    usage: &HashMap<String, UsageEntry>,
) -> SearchResult {
    // Artwork is fetched per row by the webview, so a search never waits on COM.
    let icon_data = None;
    let mut actions = SearchResult::base_actions(&item.kind);
    if item.kind == ResultKind::File {
        let is_image = item
            .path
            .as_deref()
            .and_then(|path| std::path::Path::new(path).extension())
            .and_then(|ext| ext.to_str())
            .map(|ext| {
                matches!(
                    ext.to_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp"
                )
            })
            .unwrap_or(false);
        if is_image {
            actions.push(ActionDescriptor {
                id: "convert_image".into(),
                label: "Convert to PNG".into(),
                shortcut: None,
                destructive: false,
            });
        }
    }
    if matches!(
        item.kind,
        ResultKind::Web | ResultKind::Alias | ResultKind::History
    ) {
        actions = with_browsers(actions);
    }
    // URI and power targets cannot be elevated, so the option would only fail.
    if item.kind == ResultKind::Command {
        let target = item.path.as_deref().unwrap_or_default();
        if target.starts_with("ms-settings:")
            || target.starts_with("shell:")
            || target.starts_with("power:")
        {
            actions.retain(|action| action.id != "run_admin");
        }
    }
    let pinned = usage.get(&item.id).map(|entry| entry.pinned).unwrap_or(false);
    actions.push(ActionDescriptor {
        id: if pinned { "unpin".into() } else { "pin".into() },
        label: if pinned {
            "Unpin".into()
        } else {
            "Pin to top".into()
        },
        shortcut: None,
        destructive: false,
    });

    SearchResult {
        id: item.id.clone(),
        title: item.title.clone(),
        subtitle: if settings.show_descriptions {
            item.subtitle.clone()
        } else {
            String::new()
        },
        path: item.path.clone(),
        kind: item.kind.clone(),
        source: item.source.clone(),
        score,
        match_reason: reason.to_string(),
        icon_text: item.icon_text.clone(),
        icon_data,
        icon_color: item.icon_color.clone(),
        actions,
        meta: item.meta.clone(),
        confirm: if item.needs_confirmation {
            Some(format!(
                "“{}” affects this PC. Run it anyway?",
                item.title
            ))
        } else {
            None
        },
    }
}

pub fn web_search_url(engine: &str, text: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect();
    match engine {
        "bing" => format!("https://www.bing.com/search?q={encoded}"),
        "duckduckgo" => format!("https://duckduckgo.com/?q={encoded}"),
        "brave" => format!("https://search.brave.com/search?q={encoded}"),
        "startpage" => format!("https://www.startpage.com/sp/search?query={encoded}"),
        "youtube" => format!("https://www.youtube.com/results?search_query={encoded}"),
        "wikipedia" => format!("https://en.wikipedia.org/w/index.php?search={encoded}"),
        "github" => format!("https://github.com/search?q={encoded}"),
        _ => format!("https://www.google.com/search?q={encoded}"),
    }
}

fn engine_name(engine: &str) -> &'static str {
    match engine {
        "bing" => "Bing",
        "duckduckgo" => "DuckDuckGo",
        "brave" => "Brave",
        "startpage" => "Startpage",
        "youtube" => "YouTube",
        "wikipedia" => "Wikipedia",
        "github" => "GitHub",
        _ => "Google",
    }
}

/// Every row that carries a URL can be opened in any installed browser, not
/// only the default one, so the choice is offered on the row itself.
fn with_browsers(mut actions: Vec<ActionDescriptor>) -> Vec<ActionDescriptor> {
    for browser in crate::browser::installed().iter().take(3) {
        actions.push(ActionDescriptor {
            id: format!("open_with:{}", browser.key),
            label: format!("Open in {}", browser.label),
            shortcut: None,
            destructive: false,
        });
    }
    actions
}

fn web_result(
    id: String,
    title: String,
    subtitle: String,
    url: String,
    source: &str,
) -> SearchResult {
    SearchResult {
        id,
        title,
        subtitle,
        path: Some(url),
        kind: ResultKind::Web,
        source: source.into(),
        score: 0,
        match_reason: "web".into(),
        icon_text: "↗".into(),
        icon_data: None,
        icon_color: "#5FC9E8".into(),
        actions: with_browsers(vec![
            ActionDescriptor {
                id: "open".into(),
                label: "Search".into(),
                shortcut: Some("Enter".into()),
                destructive: false,
            },
            ActionDescriptor {
                id: "copy_url".into(),
                label: "Copy URL".into(),
                shortcut: Some("Ctrl+C".into()),
                destructive: false,
            },
        ]),
        meta: None,
        confirm: None,
    }
}

fn alias_result(alias: &settings::Alias, text: &str, url: String) -> SearchResult {
    SearchResult {
        id: format!("alias:{}:{text}", alias.keyword),
        title: if text.is_empty() {
            format!("Open {}", alias.name)
        } else {
            format!("Search {} for “{}”", alias.name, text)
        },
        subtitle: url.clone(),
        path: Some(url),
        kind: ResultKind::Alias,
        source: alias.name.clone(),
        score: 0,
        match_reason: "alias".into(),
        icon_text: alias
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "↗".into()),
        icon_data: None,
        icon_color: "#6FD3A8".into(),
        actions: with_browsers(vec![
            ActionDescriptor {
                id: "open".into(),
                label: "Open URL".into(),
                shortcut: Some("Enter".into()),
                destructive: false,
            },
            ActionDescriptor {
                id: "copy_url".into(),
                label: "Copy URL".into(),
                shortcut: Some("Ctrl+C".into()),
                destructive: false,
            },
        ]),
        meta: None,
        confirm: None,
    }
}

fn suggestions(
    state: &AppState,
    settings: &Settings,
    usage: &HashMap<String, UsageEntry>,
) -> Vec<SearchResult> {
    let index = state.index.read();
    let mut scored: Vec<(&IndexItem, i32, String)> = Vec::new();

    for item in index.items.iter() {
        if !provider_enabled(&item.kind, &settings.providers) {
            continue;
        }
        let (boost, pinned) = usage_boost(usage, &item.id, &settings.ranking);
        if !pinned && boost <= 0 {
            continue;
        }
        let category = if settings.ranking.category_boost {
            item.kind.category_boost()
        } else {
            0
        };
        scored.push((
            item,
            boost + category + if pinned { 400 } else { 0 },
            if pinned {
                "pinned".to_string()
            } else {
                "frequent".to_string()
            },
        ));
    }

    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title)));

    if scored.len() < 6 {
        let mut extra: Vec<&IndexItem> = index
            .items
            .iter()
            .filter(|item| item.kind == ResultKind::App)
            .filter(|item| !scored.iter().any(|(existing, _, _)| existing.id == item.id))
            .take(6 - scored.len())
            .collect();
        extra.sort_by(|a, b| a.title.cmp(&b.title));
        for item in extra {
            scored.push((item, 100, "suggestion".to_string()));
        }
    }

    if settings.providers.browser {
        let mut recent: Vec<&IndexItem> = index
            .items
            .iter()
            .filter(|item| item.kind == ResultKind::History)
            .filter(|item| !scored.iter().any(|(existing, _, _)| existing.id == item.id))
            .collect();
        recent.sort_by(|a, b| {
            history_boost(b)
                .cmp(&history_boost(a))
                .then_with(|| b.modified.unwrap_or(0).cmp(&a.modified.unwrap_or(0)))
        });
        for item in recent.into_iter().take(3) {
            scored.push((item, 90, "recent".to_string()));
        }
    }

    let limit = settings.result_limit.clamp(1, 200).min(10);
    let mut seen = HashSet::new();
    scored
        .into_iter()
        .filter(|(item, _, _)| seen.insert(item.id.clone()))
        .take(limit)
        .map(|(item, score, reason)| to_result(item, score, &reason, settings, usage))
        .collect()
}




fn note_row(entry: &crate::database::NoteRow) -> SearchResult {
    SearchResult {
        id: format!("note:{}", entry.id),
        title: entry.text.clone(),
        subtitle: format!("Note · {}", ago(entry.created_at)),
        path: Some(format!("note:{}", entry.id)),
        kind: ResultKind::Note,
        source: "Note".into(),
        score: 900,
        match_reason: "note".into(),
        icon_text: "✎".into(),
        icon_data: None,
        icon_color: "#C9B0F2".into(),
        actions: SearchResult::base_actions(&ResultKind::Note),
        meta: None,
        confirm: None,
    }
}

fn new_note_row(text: &str) -> SearchResult {
    SearchResult {
        id: format!("newnote:{text}"),
        title: format!("Save note: {text}"),
        subtitle: "Note · stored on this PC".into(),
        path: Some(format!("newnote:{text}")),
        kind: ResultKind::Note,
        source: "Note".into(),
        score: 900,
        match_reason: "new-note".into(),
        icon_text: "✎".into(),
        icon_data: None,
        icon_color: "#C9B0F2".into(),
        actions: vec![
            ActionDescriptor {
                id: "save_note".into(),
                label: "Save note".into(),
                shortcut: Some("Enter".into()),
                destructive: false,
            },
            ActionDescriptor {
                id: "cancel_timer".into(),
                label: "Discard".into(),
                shortcut: None,
                destructive: false,
            },
        ],
        meta: None,
        confirm: None,
    }
}

fn snippet_row(entry: &crate::database::SnippetRow) -> SearchResult {
    let preview = entry.text.split_whitespace().collect::<Vec<_>>().join(" ");
    SearchResult {
        id: format!("snippet:{}", entry.id),
        title: entry.keyword.clone(),
        subtitle: if preview.chars().count() > 72 {
            format!("Snippet · {}…", preview.chars().take(71).collect::<String>())
        } else {
            format!("Snippet · {preview}")
        },
        path: Some(format!("snippet:{}", entry.id)),
        kind: ResultKind::Snippet,
        source: "Snippet".into(),
        score: 900,
        match_reason: "snippet".into(),
        icon_text: "❯".into(),
        icon_data: None,
        icon_color: "#7ED0E8".into(),
        actions: SearchResult::base_actions(&ResultKind::Snippet),
        meta: None,
        confirm: None,
    }
}

fn save_snippet_row(keyword: &str, text: &str) -> SearchResult {
    let preview = text.split_whitespace().collect::<Vec<_>>().join(" ");
    SearchResult {
        id: format!("newsnippet:{keyword}"),
        title: format!("Save snippet “{keyword}”"),
        subtitle: if preview.chars().count() > 72 {
            format!("{}…", preview.chars().take(71).collect::<String>())
        } else {
            preview
        },
        path: Some(format!("newsnippet:{keyword}:{text}")),
        kind: ResultKind::Snippet,
        source: "Snippet".into(),
        score: 900,
        match_reason: "new-snippet".into(),
        icon_text: "❯".into(),
        icon_data: None,
        icon_color: "#7ED0E8".into(),
        actions: vec![ActionDescriptor {
            id: "save_snippet".into(),
            label: "Save snippet".into(),
            shortcut: Some("Enter".into()),
            destructive: false,
        }],
        meta: None,
        confirm: None,
    }
}

fn reminder_row(entry: &crate::database::ReminderRow) -> SearchResult {
    SearchResult {
        id: format!("reminder:{}", entry.id),
        title: entry.text.clone(),
        subtitle: format!("Reminder {}", crate::reminders::describe_due(entry.due)),
        path: Some(format!("reminder:{}", entry.id)),
        kind: ResultKind::Reminder,
        source: "Reminder".into(),
        score: 900,
        match_reason: "reminder".into(),
        icon_text: "◔".into(),
        icon_data: None,
        icon_color: "#F0B86E".into(),
        actions: SearchResult::base_actions(&ResultKind::Reminder),
        meta: None,
        confirm: None,
    }
}

fn timer_row(secs: u64, human: &str) -> SearchResult {
    SearchResult {
        id: format!("timer:{secs}"),
        title: format!("Start a {human} timer"),
        subtitle: format!("Timer · press Enter to start"),
        path: Some(format!("timer:{secs}")),
        kind: ResultKind::Reminder,
        source: "Timer".into(),
        score: 900,
        match_reason: "timer".into(),
        icon_text: "◷".into(),
        icon_data: None,
        icon_color: "#8FD9C4".into(),
        actions: vec![
            ActionDescriptor {
                id: "start_timer".into(),
                label: "Start timer".into(),
                shortcut: Some("Enter".into()),
                destructive: false,
            },
            ActionDescriptor {
                id: "cancel_timer".into(),
                label: "Never mind".into(),
                shortcut: None,
                destructive: false,
            },
        ],
        meta: None,
        confirm: None,
    }
}

fn remind_row(due: i64, text: &str) -> SearchResult {
    SearchResult {
        id: format!("remind:{due}:{text}"),
        title: if text.is_empty() {
            "Set a reminder".into()
        } else {
            format!("Remind me: {text}")
        },
        subtitle: format!("at {}", crate::reminders::describe_due(due)),
        path: Some(format!("remind:{due}:{text}")),
        kind: ResultKind::Reminder,
        source: "Reminder".into(),
        score: 900,
        match_reason: "remind".into(),
        icon_text: "◔".into(),
        icon_data: None,
        icon_color: "#F0B86E".into(),
        actions: vec![ActionDescriptor {
            id: "add_reminder".into(),
            label: "Set reminder".into(),
            shortcut: Some("Enter".into()),
            destructive: false,
        }],
        meta: None,
        confirm: None,
    }
}


fn answer_row(answer: &crate::answers::Answer, engine: &str) -> SearchResult {
    let mut actions = vec![
        ActionDescriptor {
            id: "open".into(),
            label: "Copy answer".into(),
            shortcut: Some("Enter".into()),
            destructive: false,
        },
        ActionDescriptor {
            id: "copy_result".into(),
            label: "Copy value".into(),
            shortcut: Some("Ctrl+C".into()),
            destructive: false,
        },
    ];
    if let Some(url) = &answer.url {
        actions.push(ActionDescriptor {
            id: "open_url".into(),
            label: "Open source".into(),
            shortcut: None,
            destructive: false,
        });
        let _ = url;
    }
    SearchResult {
        id: format!("answer:{}", answer.copy),
        title: answer.title.clone(),
        subtitle: answer.subtitle.clone(),
        path: Some(answer.copy.clone()),
        kind: ResultKind::Answer,
        source: engine.to_string(),
        score: 20_000,
        match_reason: "answer".into(),
        icon_text: "✦".into(),
        icon_data: None,
        icon_color: "#7AA2FF".into(),
        actions,
        meta: answer.url.clone(),
        confirm: None,
    }
}

fn suggestion_row(text: &str, index: usize) -> SearchResult {
    SearchResult {
        id: format!("suggest:{index}:{}", text.to_lowercase()),
        title: text.to_string(),
        subtitle: "Web suggestion".into(),
        path: Some(text.to_string()),
        kind: ResultKind::Suggestion,
        source: "Suggestions".into(),
        score: 900,
        match_reason: "suggestion".into(),
        icon_text: "↗".into(),
        icon_data: None,
        icon_color: "#5FC9E8".into(),
        actions: SearchResult::base_actions(&ResultKind::Suggestion),
        meta: None,
        confirm: None,
    }
}

/// Starts the network work for a query in the background and re-runs the
/// search when it lands, so typing never waits on the internet.
fn spawn_online(state: &AppState, query: &str, answer_kind: Option<&str>) {
    let Some(app) = state.app.get().cloned() else {
        return;
    };
    let key = query.trim().to_lowercase();
    {
        let mut inflight = state.online_inflight.lock().unwrap_or_else(|e| e.into_inner());
        if !inflight.insert(key.clone()) {
            return;
        }
    }
    let settings = state.settings.read().unwrap().clone();
    let query = query.to_string();
    let answer_kind = answer_kind.map(|kind| kind.to_string());
    std::thread::spawn(move || {
        if settings.search_suggestions {
            if let Some(items) = crate::answers::fetch_suggestions(&query) {
                crate::answers::store_suggestions(&query, items);
            }
        }
        if let Some(kind) = answer_kind.as_deref() {
            if let Some(answer) = crate::answers::fetch(&query, kind) {
                let ttl = if kind == "weather" { 600 } else { 3600 };
                crate::answers::store_answer(&query, answer, ttl);
            }
        }
        let state = app.state::<AppState>();
        state
            .online_inflight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&query.to_lowercase());
        let _ = app.emit("online-ready", (&query).clone());
    });
}

fn ago(then: i64) -> String {
    let seconds = chrono::Utc::now().timestamp().saturating_sub(then).max(0);
    if seconds < 45 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{} min ago", (seconds / 60).max(1))
    } else if seconds < 86_400 {
        format!("{} h ago", seconds / 3600)
    } else if seconds < 2_592_000 {
        format!("{} d ago", seconds / 86_400)
    } else {
        chrono::DateTime::from_timestamp(then, 0)
            .map(|at| at.format("%d %b %Y").to_string())
            .unwrap_or_else(|| "earlier".into())
    }
}

fn clip_row(entry: &ClipRow) -> SearchResult {
    let first_line = entry
        .text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim();
    let single_line = first_line.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if single_line.chars().count() > 64 {
        format!("{}…", single_line.chars().take(63).collect::<String>())
    } else {
        single_line
    };
    let extra = entry.text.lines().count().saturating_sub(1);
    SearchResult {
        id: format!("clip:{}", entry.id),
        title,
        subtitle: if extra > 0 {
            format!(
                "Copied {} · {extra} more line{}",
                ago(entry.created_at),
                if extra == 1 { "" } else { "s" }
            )
        } else {
            format!("Copied {}", ago(entry.created_at))
        },
        path: Some(entry.text.clone()),
        kind: ResultKind::Clipboard,
        source: "Clipboard".into(),
        score: 900,
        match_reason: "clipboard".into(),
        icon_text: "⎘".into(),
        icon_data: None,
        icon_color: "#9BB0FF".into(),
        actions: SearchResult::base_actions(&ResultKind::Clipboard),
        meta: None,
        confirm: None,
    }
}

/// `clip` and `clip <text>` browse the clipboard history. It is a prefix rather
/// than an always-on provider so ordinary searches are not polluted by
/// whatever happened to be copied recently.
fn clipboard_rows(state: &AppState, settings: &Settings, needle: &str) -> Vec<SearchResult> {
    if !settings.clipboard_history {
        return Vec::new();
    }
    let needle = needle.to_lowercase();
    let entries = state.clipboard.read().unwrap_or_else(|e| e.into_inner());
    entries
        .iter()
        .filter(|entry| needle.is_empty() || entry.text.to_lowercase().contains(&needle))
        .take(settings.result_limit.clamp(1, 200))
        .map(clip_row)
        .collect()
}

pub fn build_search(state: &AppState, raw: &str) -> SearchResponse {
    let started = Instant::now();
    let settings = state.settings.read().unwrap().clone();
    let usage = state.usage.read().unwrap().clone();
    let parsed = query::parse(raw);

    if raw.trim().is_empty() {
        let results = suggestions(state, &settings, &usage);
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    let lower_raw = raw.trim().to_lowercase();

    if let Some(rest) = lower_raw.strip_prefix(':') {
        let rows: Vec<SearchResult> = crate::emoji::search(rest, 12)
            .into_iter()
            .map(|entry| SearchResult {
                id: format!("emoji:{}", entry.name),
                title: entry.name.to_string(),
                subtitle: "Emoji".into(),
                path: Some(entry.glyph.to_string()),
                kind: ResultKind::Emoji,
                source: "Emoji".into(),
                score: 900,
                match_reason: "emoji".into(),
                icon_text: entry.glyph.to_string(),
                icon_data: None,
                icon_color: "#E5C07B".into(),
                actions: SearchResult::base_actions(&ResultKind::Emoji),
                meta: None,
                confirm: None,
            })
            .collect();
        let index = state.index.read();
        let empty = rows.is_empty();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: if empty {
                Some("No emoji matched. Try :fire, :check, or :rocket.".into())
            } else {
                None
            },
        };
    }

    if let Some(rest) = raw.trim().strip_prefix("emoji ") {
        let rows: Vec<SearchResult> = crate::emoji::search(rest, 12)
            .into_iter()
            .map(|entry| SearchResult {
                id: format!("emoji:{}", entry.name),
                title: entry.name.to_string(),
                subtitle: "Emoji".into(),
                path: Some(entry.glyph.to_string()),
                kind: ResultKind::Emoji,
                source: "Emoji".into(),
                score: 900,
                match_reason: "emoji".into(),
                icon_text: entry.glyph.to_string(),
                icon_data: None,
                icon_color: "#E5C07B".into(),
                actions: SearchResult::base_actions(&ResultKind::Emoji),
                meta: None,
                confirm: None,
            })
            .collect();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    if lower_raw == "notes" {
        let rows: Vec<SearchResult> = state
            .notes
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(note_row)
            .collect();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    if let Some(rest) = raw.trim().strip_prefix("note ") {
        let text = rest.trim();
        let rows = if text.is_empty() {
            Vec::new()
        } else {
            vec![new_note_row(text)]
        };
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    if lower_raw == "snips" || lower_raw == "snippets" || lower_raw == "snip" {
        let rows: Vec<SearchResult> = state
            .snippets
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(snippet_row)
            .collect();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: Some("Save with “snip keyword = text”, then type “snip keyword” to paste it.".into()),
        };
    }

    if let Some(rest) = raw.trim().strip_prefix("snip ") {
        let rest = rest.trim();
        let rows = if let Some((keyword, text)) = rest.split_once('=') {
            let keyword = keyword.trim();
            let text = text.trim();
            if keyword.is_empty() || text.is_empty() {
                Vec::new()
            } else {
                vec![save_snippet_row(keyword, text)]
            }
        } else {
            let needle = rest.to_lowercase();
            state
                .snippets
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .filter(|entry| entry.keyword.to_lowercase().contains(&needle))
                .map(snippet_row)
                .collect()
        };
        let index = state.index.read();
        let empty = rows.is_empty();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: if empty {
                Some("No snippet by that name. Save one with “snip keyword = text”.".into())
            } else {
                None
            },
        };
    }

    if lower_raw == "reminders" || lower_raw == "remind" {
        let rows: Vec<SearchResult> = state
            .reminders
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(reminder_row)
            .collect();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    if let Some(rest) = lower_raw.strip_prefix("remind ") {
        let rows = match crate::reminders::parse_due(rest) {
            Some((due, text)) => vec![remind_row(due, &text)],
            None => Vec::new(),
        };
        let empty = rows.is_empty();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: if empty {
                Some("Say it like “remind 18:00 call mom” or “remind 2026-12-01 09:00 renew passport”.".into())
            } else {
                None
            },
        };
    }

    if let Some(rest) = lower_raw.strip_prefix("timer ") {
        let rows = match crate::reminders::parse_duration(rest) {
            Some(duration) => vec![timer_row(duration.seconds, &duration.human)],
            None => Vec::new(),
        };
        let empty = rows.is_empty();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: if empty {
                Some("Give the timer a length: timer 10m, timer 90s, timer 1h30m.".into())
            } else {
                None
            },
        };
    }

    if lower_raw == "timers" {
        let now = chrono::Utc::now().timestamp();
        let rows: Vec<SearchResult> = state
            .timers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(due, _)| *due > now)
            .map(|(due, label)| SearchResult {
                id: format!("timer:{due}"),
                title: label.clone(),
                subtitle: crate::reminders::describe_due(*due),
                path: Some(format!("timer:{due}")),
                kind: ResultKind::Reminder,
                source: "Timer".into(),
                score: 900,
                match_reason: "timer".into(),
                icon_text: "◷".into(),
                icon_data: None,
                icon_color: "#8FD9C4".into(),
                actions: vec![ActionDescriptor {
                    id: "cancel_timer".into(),
                    label: "Cancel timer".into(),
                    shortcut: Some("Enter".into()),
                    destructive: true,
                }],
                meta: None,
                confirm: None,
            })
            .collect();
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    let lower_raw = raw.trim().to_lowercase();
    if lower_raw == "clip"
        || lower_raw == "clipboard"
        || lower_raw.starts_with("clip ")
        || lower_raw.starts_with("clipboard ")
    {
        let needle = lower_raw
            .strip_prefix("clipboard")
            .or_else(|| lower_raw.strip_prefix("clip"))
            .unwrap_or("")
            .trim()
            .to_string();
        let rows = clipboard_rows(state, &settings, &needle);
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            results: rows,
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    // A lone `!` browses the whole alias catalogue, and `!yo` narrows it. This
    // is the discoverable way to reach the sites that do not fit in the prompt.
    let trimmed_raw = raw.trim();
    if trimmed_raw.starts_with('!') && !trimmed_raw.chars().any(char::is_whitespace) {
        let needle = trimmed_raw.trim_start_matches('!').to_lowercase();
        let mut rows: Vec<(u8, SearchResult)> = settings
            .aliases
            .iter()
            .filter(|alias| alias.enabled)
            .filter_map(|alias| {
                let keyword = alias.keyword.to_lowercase();
                let name = alias.name.to_lowercase();
                if !needle.is_empty()
                    && !keyword.contains(&needle)
                    && !name.contains(&needle)
                {
                    return None;
                }
                let root = query::alias_root(alias)?;
                let rank = if needle.is_empty() {
                    0
                } else if keyword == needle || name == needle {
                    0
                } else if keyword.starts_with(&needle) {
                    1
                } else {
                    2
                };
                Some((rank, alias_result(alias, "", root)))
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.title.cmp(&b.1.title)));
        let index = state.index.read();
        return SearchResponse {
            query: raw.to_string(),
            // Browsing the catalogue is a list view, so it is not bound by the
            // normal result limit.
            results: rows
                .into_iter()
                .take(settings.result_limit.max(24))
                .map(|(_, row)| row)
                .collect(),
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    // A lone `>` browses every built-in command, and `>upd` narrows it. This
    // mirrors `!` for sites and makes the command catalogue discoverable.
    if trimmed_raw.starts_with('>') && !trimmed_raw.chars().any(char::is_whitespace) {
        let needle = trimmed_raw.trim_start_matches('>').to_lowercase();
        let index = state.index.read();
        let mut rows: Vec<(u8, SearchResult)> = index
            .items
            .iter()
            .filter(|item| item.kind == ResultKind::Command)
            .filter_map(|item| {
                let title = item.title.to_lowercase();
                let subtitle = item.subtitle.to_lowercase();
                if !needle.is_empty()
                    && !title.contains(&needle)
                    && !subtitle.contains(&needle)
                {
                    return None;
                }
                let rank = if needle.is_empty() || title == needle {
                    0
                } else if title.starts_with(&needle) {
                    1
                } else if title.contains(&needle) {
                    2
                } else {
                    3
                };
                Some((
                    rank,
                    to_result(item, 1000, "command", &settings, &usage),
                ))
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.title.cmp(&b.1.title)));
        return SearchResponse {
            query: raw.to_string(),
            results: rows.into_iter().map(|(_, row)| row).collect(),
            took_ms: started.elapsed().as_millis() as u64,
            total_candidates: index.items.len(),
            index_ready: index.ready,
            index_count: index.items.len(),
            error: None,
        };
    }

    let index = state.index.read();
    let mut head: Vec<SearchResult> = Vec::new();
    let mut web_rows: Vec<SearchResult> = Vec::new();
    let mut error = if parsed.errors.is_empty() {
        None
    } else {
        Some(parsed.errors.join(" "))
    };

    let web_allowed = settings.providers.web && !parsed.file_only && scope_allows(&parsed.only, &ResultKind::Web);

    if settings.providers.calculator && parsed.only.is_empty() {
        if let Some(value) = query::evaluate(&parsed.text) {
            head.push(SearchResult {
                id: "calculator:result".into(),
                title: value.clone(),
                subtitle: format!("Calculator · {}", parsed.text),
                path: Some(value.clone()),
                kind: ResultKind::Calculator,
                source: "Calculator".into(),
                score: 20_000,
                match_reason: "calculated".into(),
                icon_text: "=".into(),
                icon_data: None,
                icon_color: settings.accent.clone(),
                actions: vec![ActionDescriptor {
                    id: "open".into(),
                    label: "Copy result".into(),
                    shortcut: Some("Enter".into()),
                    destructive: false,
                }],
                meta: None,
                confirm: None,
            });
        }
    }

    if parsed.only.is_empty() && !parsed.file_only && !parsed.text.trim().is_empty() {
        let text = parsed.text.trim();

        // Local answers (units, dates) need no permission and no network.
        if let Some(answer) = crate::answers::local(text) {
            head.push(answer_row(&answer, "Instant"));
        }

        if settings.online_answers {
            if let Some(kind) = crate::answers::needs_online(text) {
                if let Some(answer) = crate::answers::cached(text) {
                    head.push(answer_row(&answer, "Online"));
                } else {
                    spawn_online(state, text, Some(kind));
                }
            } else if settings.search_suggestions {
                let cached = crate::answers::cached_suggestions(text);
                match cached {
                    Some(items) if !items.is_empty() => {
                        for (index, item) in items.into_iter().take(5).enumerate() {
                            head.push(suggestion_row(&item, index));
                        }
                    }
                    Some(_) => {}
                    None => spawn_online(state, text, None),
                }
            }
        }
    }

    let alias_match = if web_allowed {
        query::resolve_alias(&parsed.text, &settings)
    } else {
        None
    };

    if let Some(found) = &alias_match {
        let row = alias_result(&found.alias, &found.text, found.url.clone());
        // A typed `!yt` or `yt …` is an instruction. A site name that happens to
        // sit inside a normal phrase ("google chrome") is only a suggestion.
        if found.explicit {
            head.push(row);
        } else {
            web_rows.push(row);
        }
    } else if web_allowed && parsed.only.is_empty() {
        if let Some(url) = query::detect_url(&parsed.text) {
            let mut row = web_result(
                format!("url:{url}"),
                url.clone(),
                "Open in your browser".into(),
                url,
                "URL",
            );
            row.match_reason = "url".into();
            head.push(row);
        } else if parsed.text.split_whitespace().count() == 1 {
            // A bare site keyword opens that site instead of searching it.
            if let Some(alias) = query::find_engine(&settings, &parsed.text) {
                if let Some(root) = query::alias_root(&alias) {
                    head.push(alias_result(&alias, "", root));
                }
            }
        }
    }

    let engine_alias = parsed
        .engine
        .as_deref()
        .and_then(|engine| query::find_engine(&settings, engine))
        .or_else(|| {
            parsed
                .site
                .as_deref()
                .and_then(|site| query::find_engine(&settings, site))
        });

    if web_allowed
        && settings.web_fallback
        && alias_match.is_none()
        && !head.iter().any(|row| row.match_reason == "url")
    {
        let text = parsed.text.trim();
        if !text.is_empty() {
            if let Some(alias) = engine_alias {
                let url = query::alias_url(&alias, text);
                web_rows.push(alias_result(&alias, text, url));
            } else {
                let mut search_text = text.to_string();
                if let Some(site) = &parsed.site {
                    search_text = format!("{search_text} site:{site}");
                }
                let url = web_search_url(&settings.search_engine, &search_text);
                web_rows.push(web_result(
                    format!("web:{}", search_text.to_lowercase()),
                    format!("Search the web for “{}”", search_text),
                    url.clone(),
                    url,
                    engine_name(&settings.search_engine),
                ));
            }
        }
    }

    let matcher_query = matcher::Query::new(&parsed.text);
    let min_weak = 300 + (settings.fuzzy_threshold * 400.0) as i32;
    let mut candidates: Vec<(&IndexItem, i32, String)> = Vec::new();

    for item in index.items.iter() {
        if !provider_enabled(&item.kind, &settings.providers) {
            continue;
        }
        if !scope_allows(&parsed.only, &item.kind) {
            continue;
        }
        if !passes_filters(item, &parsed) {
            continue;
        }

        let (base, reason) = if parsed.text.is_empty() {
            (600, "filter".to_string())
        } else {
            match score_item(
                &matcher_query,
                item,
                settings.typo_tolerance,
                min_weak,
            ) {
                Some(value) => value,
                None => continue,
            }
        };

        let (boost, pinned) = usage_boost(&usage, &item.id, &settings.ranking);
        let category = if settings.ranking.category_boost {
            item.kind.category_boost()
        } else {
            0
        };
        let weight = provider_weight(&item.kind, &settings.providers);
        let weighted = (base as f32 * weight) as i32;
        candidates.push((
            item,
            weighted + boost + category + history_boost(item),
            if pinned { "pinned".to_string() } else { reason },
        ));
    }

    if parsed.text.is_empty() {
        candidates.sort_by(|a, b| {
            b.0.modified
                .unwrap_or(0)
                .cmp(&a.0.modified.unwrap_or(0))
                .then_with(|| b.1.cmp(&a.1))
        });
    } else {
        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.title.to_lowercase().cmp(&b.0.title.to_lowercase()))
        });
    }

    // A local result that matched an exact word or a prefix is something the
    // user named on purpose. Everything fuzzier loses to the browser, because
    // typing a phrase usually means "look this up".
    let strong_cut = candidates
        .iter()
        .take(3)
        .take_while(|(_, _, reason)| {
            matches!(
                reason.as_str(),
                "exact" | "word" | "prefix" | "initials" | "tokens-exact" | "pinned"
            )
        })
        .count();

    let mut results = head;
    let push_local = |results: &mut Vec<SearchResult>, count: usize| {
        for (item, score, reason) in candidates.iter().take(count) {
            results.push(to_result(item, *score, reason, &settings, &usage));
        }
    };

    if web_rows.is_empty() {
        push_local(&mut results, candidates.len());
    } else if strong_cut == 0 {
        results.extend(web_rows);
        push_local(&mut results, candidates.len());
    } else {
        push_local(&mut results, strong_cut);
        results.extend(web_rows);
        let rest = candidates.len().saturating_sub(strong_cut);
        for (item, score, reason) in candidates.iter().skip(strong_cut).take(rest) {
            results.push(to_result(item, *score, reason, &settings, &usage));
        }
    }

    let limit = settings.result_limit.clamp(1, 200);
    let mut dedupe = HashSet::new();
    results.retain(|row| dedupe.insert(row.id.clone()));
    results.truncate(limit);

    if results.is_empty() && error.is_none() {
        error = Some(
            "No matches. Try a different word, use ext:, type:, modified: to filter, or press Enter to search the web."
                .into(),
        );
    }

    SearchResponse {
        query: raw.to_string(),
        results,
        took_ms: started.elapsed().as_millis() as u64,
        total_candidates: index.items.len(),
        index_ready: index.ready,
        index_count: index.items.len(),
        error,
    }
}

#[tauri::command]
pub fn search(state: State<'_, AppState>, query: String) -> SearchResponse {
    let response = build_search(&state, &query);
    state.remember_results(&response.results);
    response
}

#[tauri::command]
pub fn get_clipboard(state: State<'_, AppState>) -> Vec<ClipRow> {
    state
        .clipboard
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
pub fn clear_clipboard(state: State<'_, AppState>) -> bool {
    let cleared = state
        .db
        .lock()
        .ok()
        .and_then(|db| db.clear_clipboard().ok())
        .is_some();
    if cleared {
        state
            .clipboard
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
    cleared
}

#[tauri::command]
pub fn get_index_status(state: State<'_, AppState>) -> IndexStatus {
    state.index.status()
}

pub fn spawn_index_build(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.index.try_start_indexing() {
        return;
    }
    let settings = state.settings.read().unwrap().clone();
    let handle = app.clone();
    std::thread::spawn(move || {
        let output = indexer::build(&settings);
        let signature = crate::browser::signature();
        let state = handle.state::<AppState>();
        state.index.replace(output.items, output.folders, output.errors);
        state.index.set_browser_signature(signature);
        let _ = handle.emit("index-status", state.index.status());
    });
}

/// Re-reads browser history only when one of the browser databases changed.
pub fn spawn_browser_refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings.read().unwrap().clone();
    if !settings.browser_history && !settings.browser_bookmarks {
        return;
    }
    {
        let index = state.index.read();
        if index.indexing {
            return;
        }
    }
    let signature = crate::browser::signature();
    if state.index.browser_signature() == Some(signature) {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let items = crate::browser::scan(&settings);
        let state = handle.state::<AppState>();
        state.index.replace_browser(items, signature);
        let _ = handle.emit("index-status", state.index.status());
    });
}

#[tauri::command]
pub fn rebuild_index(app: AppHandle, state: State<'_, AppState>) -> IndexStatus {
    spawn_index_build(&app);
    state.index.status()
}

#[tauri::command]
pub fn perform_action(
    app: AppHandle,
    state: State<'_, AppState>,
    item_id: String,
    action: String,
    query: String,
    confirmed: bool,
) -> ActionResult {
    // Web searches, aliases, and calculator rows are generated per query and
    // never stored in the index, so they resolve from the last search instead.
    let item = match state
        .index
        .find(&item_id)
        .or_else(|| state.find_result(&item_id).map(|row| IndexItem::from_result(&row)))
    {
        Some(item) => item,
        None => {
            return ActionResult {
                ok: false,
                message: "That result is out of date. Search again and it will be back.".into(),
                close_window: false,
                refresh: true,
            };
        }
    };

    let needs_confirmation = action == "delete" || (item.needs_confirmation && action == "open");
    if needs_confirmation && !confirmed {
        return ActionResult {
            ok: false,
            message: "Confirmation required".into(),
            close_window: false,
            refresh: false,
        };
    }

    let result = actions::execute(&app, &state, &item, &action, &query);

    if result.ok && action == "delete" {
        state.index.remove(&item_id);
    }

    if result.close_window {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }

    result
}

#[derive(Debug, Serialize)]
pub struct SettingsSaveResult {
    pub settings: Settings,
    pub warning: Option<String>,
    pub index_rebuild: bool,
}

fn apply_autostart(app: &AppHandle, enabled: bool) {
    let manager = app.autolaunch();
    let outcome = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    if let Err(error) = outcome {
        eprintln!("Flint: autostart update failed: {error}");
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<SettingsSaveResult, String> {
    let previous = state.settings.read().unwrap().clone();

    let mut next = settings;
    next.hotkey = next.hotkey.trim().to_string();
    settings::parse_shortcut(&next.hotkey)?;
    next.result_limit = next.result_limit.clamp(1, 200);
    next.max_depth = next.max_depth.clamp(1, 12);
    next.font_size = next.font_size.clamp(11, 20);
    next.icon_size = next.icon_size.clamp(20, 44);
    next.opacity = next.opacity.clamp(0.7, 1.0);
    next.corner_radius = next.corner_radius.clamp(0, 24);
    next.history_retention_days = next.history_retention_days.clamp(0, 3650);
    next.debounce_ms = next.debounce_ms.clamp(0, 500);
    next.fuzzy_threshold = next.fuzzy_threshold.clamp(0.0, 1.0);
    next.browser_max_entries = next.browser_max_entries.clamp(100, 100_000);
    next.reveal_ms = next.reveal_ms.clamp(80, 500);
    if !matches!(next.reveal.as_str(), "bubble" | "rise" | "fade" | "none") {
        next.reveal = "bubble".into();
    }
    if !matches!(
        next.window_shadow.as_str(),
        "soft" | "strong" | "none"
    ) {
        next.window_shadow = "soft".into();
    }
    next.clipboard_max_entries = next.clipboard_max_entries.clamp(20, 2000);
    if !matches!(
        next.window_position.as_str(),
        "center" | "top" | "remember"
    ) {
        next.window_position = "center".into();
    }
    if !matches!(next.browser_history_scope.as_str(), "pages" | "sites") {
        next.browser_history_scope = "sites".into();
    }

    let removed: Vec<String> = previous
        .aliases
        .iter()
        .filter(|old| {
            !next
                .aliases
                .iter()
                .any(|new| new.keyword.eq_ignore_ascii_case(&old.keyword))
        })
        .map(|alias| alias.keyword.to_lowercase())
        .collect();
    for keyword in removed {
        if !next.removed_aliases.iter().any(|item| item == &keyword) {
            next.removed_aliases.push(keyword);
        }
    }
    let live: HashSet<String> = next
        .aliases
        .iter()
        .map(|alias| alias.keyword.to_lowercase())
        .collect();
    next.removed_aliases.retain(|keyword| !live.contains(keyword));

    let (effective_hotkey, warning, effective_selection) =
        settings::register_all(&app, &next.hotkey, &next.selection_hotkey);
    next.hotkey = effective_hotkey;
    next.selection_hotkey = effective_selection;

    settings::save(&app, &next)?;
    *state.settings.write().unwrap() = next.clone();

    apply_autostart(&app, next.launch_at_login);

    if let Some(tray) = app.tray_by_id("flint-tray") {
        let _ = tray.set_visible(next.show_tray);
    }

    if previous.window_position != next.window_position {
        crate::window::reposition(&app);
    }
    if previous.clipboard_max_entries != next.clipboard_max_entries {
        let state_settings = next.clipboard_max_entries;
        if let Ok(mut items) = state.clipboard.write() {
            items.truncate(state_settings);
        }
    }

    let index_rebuild = previous.file_index_enabled != next.file_index_enabled
        || previous.indexed_folders != next.indexed_folders
        || previous.exclusions != next.exclusions
        || previous.max_depth != next.max_depth
        || previous.show_hidden != next.show_hidden
        || previous.browser_history != next.browser_history
        || previous.browser_bookmarks != next.browser_bookmarks
        || previous.browser_max_entries != next.browser_max_entries
        || previous.browser_history_scope != next.browser_history_scope;

    if index_rebuild {
        spawn_index_build(&app);
    }

    Ok(SettingsSaveResult {
        settings: next,
        warning,
        index_rebuild,
    })
}

/// Restores every setting to its shipped default and rebuilds what depends on
/// them. Files, browser data, and usage history are untouched.
#[tauri::command]
pub fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsSaveResult {
    let mut next = Settings::default();
    let (effective_hotkey, warning, effective_selection) =
        settings::register_all(&app, &next.hotkey, &next.selection_hotkey);
    next.hotkey = effective_hotkey;
    next.selection_hotkey = effective_selection;

    if let Err(error) = settings::save(&app, &next) {
        eprintln!("Flint: could not write defaults: {error}");
    }
    *state.settings.write().unwrap() = next.clone();

    apply_autostart(&app, next.launch_at_login);
    if let Some(tray) = app.tray_by_id("flint-tray") {
        let _ = tray.set_visible(next.show_tray);
    }
    spawn_index_build(&app);

    SettingsSaveResult {
        settings: next,
        warning,
        index_rebuild: true,
    }
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        tauri_version: tauri::VERSION.to_string(),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        data_dir: settings::data_dir(&app).to_string_lossy().to_string(),
    }
}

#[tauri::command]
pub fn get_recent_queries(state: State<'_, AppState>, limit: usize) -> Vec<RecentQuery> {
    state
        .db
        .lock()
        .ok()
        .and_then(|db| db.recent_queries(limit.clamp(1, 50)).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_browser_history(state: State<'_, AppState>, limit: usize) -> Vec<SearchResult> {
    let settings = state.settings.read().unwrap().clone();
    let usage = state.usage.read().unwrap().clone();
    let index = state.index.read();
    let mut rows: Vec<&IndexItem> = index
        .items
        .iter()
        .filter(|item| item.kind == ResultKind::History)
        .collect();
    rows.sort_by(|a, b| {
        b.modified
            .unwrap_or(0)
            .cmp(&a.modified.unwrap_or(0))
            .then_with(|| b.popularity.cmp(&a.popularity))
    });
    rows.into_iter()
        .take(limit.clamp(1, 500))
        .map(|item| to_result(item, 0, "browser", &settings, &usage))
        .collect()
}

#[tauri::command]
pub fn detected_browsers() -> Vec<String> {
    crate::browser::detected_browsers()
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>, limit: usize) -> Vec<HistoryEntry> {
    state
        .db
        .lock()
        .ok()
        .and_then(|db| db.recent_history(limit.clamp(1, 500)).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "Database busy".to_string())?;
    db.clear_history().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_usage(state: State<'_, AppState>) -> Result<(), String> {
    {
        let db = state.db.lock().map_err(|_| "Database busy".to_string())?;
        db.reset_usage().map_err(|e| e.to_string())?;
    }
    state.usage.write().unwrap().clear();
    Ok(())
}

#[tauri::command]
pub fn set_pinned(state: State<'_, AppState>, item_id: String, pinned: bool) -> Result<(), String> {
    {
        let db = state.db.lock().map_err(|_| "Database busy".to_string())?;
        db.set_pinned(&item_id, pinned).map_err(|e| e.to_string())?;
    }
    let mut usage = state.usage.write().unwrap();
    let entry = usage.entry(item_id).or_default();
    entry.pinned = pinned;
    if entry.last_used == 0 {
        entry.last_used = chrono::Utc::now().timestamp();
    }
    Ok(())
}

#[tauri::command]
pub fn complete_onboarding(app: AppHandle, state: State<'_, AppState>) -> Result<Settings, String> {
    let mut settings = state.settings.read().unwrap().clone();
    settings.onboarding_done = true;
    settings::save(&app, &settings)?;
    *state.settings.write().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = settings::data_dir(&app);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    crate::window::hide(&app);
}

#[tauri::command]
pub fn show_window(app: AppHandle) {
    crate::window::show(&app);
}

#[tauri::command]
pub fn toggle_window(app: AppHandle) {
    crate::window::toggle(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    crate::window::quit(&app);
}

/// One row's real Windows artwork. Called lazily by the list, then cached.
/// Extraction talks to the shell, so it must never occupy the command thread
/// that keystrokes arrive on.
#[tauri::command]
pub async fn icon_data(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || crate::icons::data_url(&path))
        .await
        .ok()
        .flatten()
}

/// Opens a web link from the About panel in the default browser. Only web
/// links are accepted, so a malformed manifest or setting cannot launch a
/// local program through this path.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    let parsed = url::Url::parse(url.trim()).map_err(|_| "That link isn't valid.".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only web links can be opened.".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|error| error.to_string())
}

/// Asks the release channel for the newest version. `manifest` exists for the
/// verification harness and for self-hosted mirrors; the UI passes nothing.
#[tauri::command]
pub async fn check_for_update(manifest: Option<String>) -> Result<crate::update::UpdateCheck, String> {
    tauri::async_runtime::spawn_blocking(move || crate::update::check(manifest.as_deref()))
        .await
        .map_err(|error| error.to_string())?
}

/// Downloads and runs the signed-off installer, then quits so NSIS can replace
/// the files. Never call this with a non-HTTPS URL.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    url: String,
    sha256: String,
    size: u64,
) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("The update link is not secure.".into());
    }
    tauri::async_runtime::spawn_blocking(move || crate::update::install(&app, &url, &sha256, size))
        .await
        .map_err(|error| error.to_string())?
}
