import type {
  ActionResult,
  AppInfo,
  HistoryEntry,
  RecentQuery,
  SearchResponse,
  SearchResult,
  Settings,
  SettingsSaveResult,
} from "./types";

const now = Math.floor(Date.now() / 1000);

const settings: Settings = {
  version: 1,
  hotkey: "Alt+Space",
  launch_at_login: false,
  start_hidden: true,
  hide_on_blur: true,
  close_behavior: "hide",
  show_tray: true,
  onboarding_done: true,
  theme: "dark",
  accent: "#7AA2FF",
  opacity: 0.97,
  density: "comfortable",
  font_size: 14,
  icon_size: 30,
  show_descriptions: true,
  corner_radius: 14,
  motion: "full",
  reveal: "bubble",
  reveal_ms: 190,
  window_shadow: "soft",
  result_limit: 40,
  debounce_ms: 50,
  search_engine: "google",
  web_fallback: true,
  fuzzy_threshold: 0.35,
  typo_tolerance: true,
  show_hidden: false,
  history_enabled: true,
  history_retention_days: 90,
  private_mode: false,
  file_index_enabled: true,
  indexed_folders: ["desktop", "documents", "downloads", "pictures", "music", "videos"],
  exclusions: ["node_modules", ".git", "target", "AppData"],
  max_depth: 6,
  browser_history: true,
  browser_bookmarks: true,
  browser_max_entries: 15000,
  browser_history_scope: "sites",
  window_position: "center",
  last_x: 0,
  last_y: 0,
  online_answers: false,
  check_updates: true,
  search_suggestions: false,
  clipboard_history: true,
  clipboard_max_entries: 200,
  selection_hotkey: "Ctrl+Alt+Space",
  ranking: {
    learning_enabled: true,
    frequency_weight: 1,
    recency_weight: 1,
    half_life_days: 30,
    pin_boost: 300,
    category_boost: true,
  },
  providers: {
    apps: true,
    files: true,
    commands: true,
    web: true,
    calculator: true,
    browser: true,
    apps_weight: 1,
    files_weight: 1,
    commands_weight: 1,
    web_weight: 1,
    calculator_weight: 1,
    browser_weight: 1,
  },
  shortcuts: {
    close: "Escape",
    next: "ArrowDown",
    prev: "ArrowUp",
    actions: "Tab",
    settings: "Ctrl+,",
    history: "Ctrl+H",
    copy_path: "Ctrl+Shift+C",
    reveal: "Ctrl+Enter",
  },
  aliases: [
    { keyword: "g", name: "Google", url_template: "https://www.google.com/search?q={query}", enabled: true },
    { keyword: "yt", name: "YouTube", url_template: "https://www.youtube.com/results?search_query={query}", enabled: true },
    { keyword: "w", name: "Wikipedia", url_template: "https://en.wikipedia.org/w/index.php?search={query}", enabled: true },
  ],
  removed_aliases: [],
};

function result(
  id: string,
  title: string,
  subtitle: string,
  kind: SearchResult["kind"],
  icon: string,
  color: string,
  meta: string | null = null,
): SearchResult {
  return {
    id,
    title,
    subtitle,
    path: null,
    kind,
    source: "Mock",
    score: 0,
    match_reason: "mock",
    icon_text: icon,
    icon_data: null,
    icon_color: color,
    actions: [
      { id: "open", label: "Open", shortcut: "Enter", destructive: false },
      { id: "pin", label: "Pin to top", shortcut: null, destructive: false },
    ],
    meta,
    confirm: null,
  };
}

const items: SearchResult[] = [
  result("app:chrome", "Google Chrome", "Google LLC", "app", "G", "#7AA2FF"),
  result("app:code", "Visual Studio Code", "Microsoft", "app", "V", "#5FC9E8"),
  result("app:terminal", "Windows Terminal", "Microsoft", "app", "W", "#9BD16F"),
  result("app:explorer", "File Explorer", "Microsoft", "app", "F", "#E8B45F"),
  result("cmd:settings", "Settings", "Windows Settings", "command", "S", "#A78BFA"),
  result("cmd:taskmgr", "Task Manager", "Processes, performance, startup", "command", "T", "#F2A06B"),
  result("file:notes", "notes.md", "Documents · Markdown", "file", "MD", "#7AA2FF", "4.2 KB"),
  result("file:invoice", "invoice-2026.pdf", "Documents · PDF", "file", "PDF", "#F07A8E", "182 KB"),
  result("file:screenshot", "screenshot.png", "Pictures · Image", "file", "IMG", "#5FC9E8", "1.1 MB"),
];

function search(query: string): SearchResponse {
  const text = query.trim().toLowerCase();
  const results = items
    .filter((item) => !text || item.title.toLowerCase().includes(text) || item.subtitle.toLowerCase().includes(text))
    .map((item, index) => ({ ...item, score: 1000 - index }))
    .slice(0, settings.result_limit);
  return {
    query,
    results,
    took_ms: 1,
    total_candidates: items.length,
    index_ready: true,
    index_count: items.length,
    error: null,
  };
}

export async function mockInvoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  switch (command) {
    case "search":
      return search(String(args?.query ?? "")) as T;
    case "get_index_status":
      return {
        ready: true,
        indexing: false,
        count: items.length,
        last_indexed: now,
        folders: ["Desktop · C:\\Users\\You\\Desktop"],
        errors: [],
      } as T;
    case "get_settings":
      return settings as T;
    case "check_for_update":
      return {
        current: "0.1.0",
        latest: "0.1.0",
        available: false,
        notes: "",
        pub_date: "",
        url: "",
        sha256: "",
        size: 0,
      } as T;
    case "save_settings":
      return {
        settings: args?.settings as Settings,
        warning: null,
        index_rebuild: false,
      } as SettingsSaveResult as T;
    case "get_app_info":
      return {
        version: "0.1.0",
        tauri_version: "2",
        os: "windows x86_64",
        data_dir: "C:\\Users\\You\\AppData\\Local\\dev.dragaditya.flint",
      } as AppInfo as T;
    case "get_recent_queries":
      return [
        { query: "chrome", count: 6, last_used: now },
        { query: "ext:pdf modified:today", count: 3, last_used: now - 4000 },
      ] as RecentQuery[] as T;
    case "get_history":
      return [] as HistoryEntry[] as T;
    case "get_browser_history":
      return items.filter((item) => item.kind === "app").slice(0, 3) as T;
    case "detected_browsers":
      return ["Chrome", "Brave", "Edge", "Firefox"] as T;
    case "perform_action":
      return {
        ok: true,
        message: "Mock action (browser preview)",
        close_window: args?.action === "open",
        refresh: false,
      } as ActionResult as T;
    case "set_pinned":
    case "clear_history":
    case "reset_usage":
    case "open_data_dir":
    case "hide_window":
    case "show_window":
    case "toggle_window":
      return undefined as T;
    case "complete_onboarding":
      return { ...settings, onboarding_done: true } as T;
    case "rebuild_index":
      return {
        ready: true,
        indexing: true,
        count: items.length,
        last_indexed: now,
        folders: [],
        errors: [],
      } as T;
    default:
      throw new Error(`Mock has no handler for ${command}`);
  }
}
