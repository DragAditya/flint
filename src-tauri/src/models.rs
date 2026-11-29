use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ResultKind {
    App,
    File,
    Folder,
    Command,
    Web,
    Calculator,
    Alias,
    History,
    Clipboard,
    Note,
    Snippet,
    Emoji,
    Answer,
    Suggestion,
    Reminder,
}

impl ResultKind {
    pub fn category_boost(&self) -> i32 {
        match self {
            Self::App => 60,
            Self::File => 6,
            Self::Folder => 20,
            Self::Command => 40,
            Self::Web => 10,
            Self::Calculator => 0,
            Self::Alias => 10,
            // A visited page is a suggestion, not an app the user named.
            Self::History => -20,
            Self::Clipboard => 34,
            Self::Note => 26,
            Self::Snippet => 26,
            Self::Emoji => 2,
            Self::Answer => 0,
            Self::Suggestion => 0,
            Self::Reminder => 34,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionDescriptor {
    pub id: String,
    pub label: String,
    pub shortcut: Option<String>,
    pub destructive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub path: Option<String>,
    pub kind: ResultKind,
    pub source: String,
    pub score: i32,
    pub match_reason: String,
    pub icon_text: String,
    /// A data URL for the item's real Windows artwork, when there is one.
    pub icon_data: Option<String>,
    pub icon_color: String,
    pub actions: Vec<ActionDescriptor>,
    pub meta: Option<String>,
    pub confirm: Option<String>,
}

impl SearchResult {
    pub fn base_actions(kind: &ResultKind) -> Vec<ActionDescriptor> {
        let mut actions = vec![ActionDescriptor {
            id: "open".into(),
            label: "Open".into(),
            shortcut: Some("Enter".into()),
            destructive: false,
        }];

        match kind {
            ResultKind::App => {
                actions.push(ActionDescriptor {
                    id: "run_admin".into(),
                    label: "Run as administrator".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "reveal".into(),
                    label: "Open file location".into(),
                    shortcut: Some("Ctrl+Enter".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "copy_path".into(),
                    label: "Copy path".into(),
                    shortcut: Some("Ctrl+Shift+C".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "properties".into(),
                    label: "Properties".into(),
                    shortcut: Some("Alt+Enter".into()),
                    destructive: false,
                });
            }
            ResultKind::File => {
                actions.push(ActionDescriptor {
                    id: "reveal".into(),
                    label: "Reveal in Explorer".into(),
                    shortcut: Some("Ctrl+Enter".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "copy_path".into(),
                    label: "Copy full path".into(),
                    shortcut: Some("Ctrl+Shift+C".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "copy_name".into(),
                    label: "Copy file name".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "open_with".into(),
                    label: "Open with".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "properties".into(),
                    label: "Properties".into(),
                    shortcut: Some("Alt+Enter".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "zip".into(),
                    label: "Compress to ZIP".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "move_downloads".into(),
                    label: "Move to Downloads".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "move_documents".into(),
                    label: "Move to Documents".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "delete".into(),
                    label: "Move to Recycle Bin".into(),
                    shortcut: None,
                    destructive: true,
                });
            }
            ResultKind::Folder => {
                actions.push(ActionDescriptor {
                    id: "terminal_here".into(),
                    label: "Open terminal here".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "copy_path".into(),
                    label: "Copy full path".into(),
                    shortcut: Some("Ctrl+Shift+C".into()),
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "reveal".into(),
                    label: "Reveal in Explorer".into(),
                    shortcut: Some("Ctrl+Enter".into()),
                    destructive: false,
                });
            }
            ResultKind::Command => {
                actions[0].label = "Run".into();
                actions.push(ActionDescriptor {
                    id: "run_admin".into(),
                    label: "Run as administrator".into(),
                    shortcut: None,
                    destructive: false,
                });
                actions.push(ActionDescriptor {
                    id: "copy_name".into(),
                    label: "Copy name".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
            }
            ResultKind::Web | ResultKind::Alias => {
                actions[0].label = "Open URL".into();
                actions.push(ActionDescriptor {
                    id: "copy_url".into(),
                    label: "Copy URL".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
            }
            ResultKind::Calculator => {
                actions[0].label = "Copy result".into();
                actions.push(ActionDescriptor {
                    id: "copy_result".into(),
                    label: "Copy result".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
            }
            ResultKind::History => {
                actions.push(ActionDescriptor {
                    id: "copy_path".into(),
                    label: "Copy".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
            }
            ResultKind::Clipboard | ResultKind::Note | ResultKind::Snippet => {
                actions[0].label = "Copy".into();
                actions.push(ActionDescriptor {
                    id: "delete_item".into(),
                    label: "Remove".into(),
                    shortcut: None,
                    destructive: true,
                });
            }
            ResultKind::Emoji => {
                actions[0].label = "Copy emoji".into();
            }
            ResultKind::Answer => {
                actions[0].label = "Copy answer".into();
            }
            ResultKind::Suggestion => {
                actions[0].label = "Search this".into();
                actions.push(ActionDescriptor {
                    id: "copy_name".into(),
                    label: "Copy suggestion".into(),
                    shortcut: Some("Ctrl+C".into()),
                    destructive: false,
                });
            }
            ResultKind::Reminder => {
                actions[0].label = "Cancel reminder".into();
            }
        }

        actions
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub query: String,
    pub results: Vec<SearchResult>,
    pub took_ms: u64,
    pub total_candidates: usize,
    pub index_ready: bool,
    pub index_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexStatus {
    pub ready: bool,
    pub indexing: bool,
    pub count: usize,
    pub last_indexed: Option<i64>,
    pub folders: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResult {
    pub ok: bool,
    pub message: String,
    pub close_window: bool,
    pub refresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentQuery {
    pub query: String,
    pub count: u32,
    pub last_used: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UsageEntry {
    pub item_id: String,
    pub count: u32,
    pub last_used: i64,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub query: String,
    pub result_id: Option<String>,
    pub action: Option<String>,
    pub created_at: i64,
}
