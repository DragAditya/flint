export type ResultKind =
  | "app"
  | "file"
  | "folder"
  | "command"
  | "web"
  | "calculator"
  | "alias"
  | "history"
  | "clipboard"
  | "note"
  | "snippet"
  | "emoji"
  | "answer"
  | "suggestion"
  | "reminder";

export interface ActionDescriptor {
  id: string;
  label: string;
  shortcut: string | null;
  destructive: boolean;
}

export interface SearchResult {
  id: string;
  title: string;
  subtitle: string;
  path: string | null;
  kind: ResultKind;
  source: string;
  score: number;
  match_reason: string;
  icon_text: string;
  /** A data URL with the item's real Windows artwork, when there is one. */
  icon_data: string | null;
  icon_color: string;
  actions: ActionDescriptor[];
  meta: string | null;
  confirm: string | null;
}

export interface SearchResponse {
  query: string;
  results: SearchResult[];
  took_ms: number;
  total_candidates: number;
  index_ready: boolean;
  index_count: number;
  error: string | null;
}

export interface IndexStatus {
  ready: boolean;
  indexing: boolean;
  count: number;
  last_indexed: number | null;
  folders: string[];
  errors: string[];
}

export interface AppInfo {
  version: string;
  tauri_version: string;
  os: string;
  data_dir: string;
}

export interface ActionResult {
  ok: boolean;
  message: string;
  close_window: boolean;
  refresh: boolean;
}

export interface RecentQuery {
  query: string;
  count: number;
  last_used: number;
}

export interface HistoryEntry {
  id: number;
  query: string;
  result_id: string | null;
  action: string | null;
  created_at: number;
}

export interface Alias {
  keyword: string;
  name: string;
  url_template: string;
  enabled: boolean;
}

export interface RankingSettings {
  learning_enabled: boolean;
  frequency_weight: number;
  recency_weight: number;
  half_life_days: number;
  pin_boost: number;
  category_boost: boolean;
}

export interface ProviderSettings {
  apps: boolean;
  files: boolean;
  commands: boolean;
  web: boolean;
  calculator: boolean;
  browser: boolean;
  apps_weight: number;
  files_weight: number;
  commands_weight: number;
  web_weight: number;
  calculator_weight: number;
  browser_weight: number;
}

export interface ShortcutSettings {
  close: string;
  next: string;
  prev: string;
  actions: string;
  settings: string;
  history: string;
  copy_path: string;
  reveal: string;
}

export interface Settings {
  version: number;
  hotkey: string;
  launch_at_login: boolean;
  start_hidden: boolean;
  hide_on_blur: boolean;
  close_behavior: string;
  show_tray: boolean;
  onboarding_done: boolean;
  theme: string;
  accent: string;
  opacity: number;
  density: string;
  font_size: number;
  icon_size: number;
  show_descriptions: boolean;
  corner_radius: number;
  motion: string;
  /** bubble | rise | fade | none */
  reveal: string;
  reveal_ms: number;
  /** soft | strong | none */
  window_shadow: string;
  result_limit: number;
  debounce_ms: number;
  search_engine: string;
  web_fallback: boolean;
  fuzzy_threshold: number;
  typo_tolerance: boolean;
  show_hidden: boolean;
  history_enabled: boolean;
  history_retention_days: number;
  private_mode: boolean;
  file_index_enabled: boolean;
  indexed_folders: string[];
  exclusions: string[];
  max_depth: number;
  browser_history: boolean;
  browser_bookmarks: boolean;
  browser_max_entries: number;
  /** "pages" keeps every visited URL; "sites" keeps one row per website. */
  browser_history_scope: "pages" | "sites";
  window_position: string;
  last_x: number;
  last_y: number;
  online_answers: boolean;
  /** One HTTPS release check per launch. Not telemetry. */
  check_updates: boolean;
  search_suggestions: boolean;
  clipboard_history: boolean;
  clipboard_max_entries: number;
  selection_hotkey: string;
  ranking: RankingSettings;
  providers: ProviderSettings;
  shortcuts: ShortcutSettings;
  aliases: Alias[];
  removed_aliases: string[];
}

export interface SettingsSaveResult {
  settings: Settings;
  warning: string | null;
  index_rebuild: boolean;
}

export interface UpdateCheck {
  current: string;
  latest: string;
  available: boolean;
  notes: string;
  pub_date: string;
  url: string;
  sha256: string;
  size: number;
}

export interface UpdateProgress {
  received: number;
  total: number;
}
