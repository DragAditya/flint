import { create } from "zustand";

import { call } from "../lib/api";
import type {
  ActionResult,
  AppInfo,
  HistoryEntry,
  IndexStatus,
  RecentQuery,
  SearchResponse,
  SearchResult,
  Settings,
  SettingsSaveResult,
  UpdateCheck,
  UpdateProgress,
} from "../lib/types";

export type Mode = "search" | "settings" | "onboarding" | "history";

interface PendingConfirm {
  actionId: string;
  title: string;
  body: string;
  label: string;
  destructive: boolean;
}

interface Toast {
  id: number;
  text: string;
  tone: "ok" | "error";
}

interface AppStore {
  ready: boolean;
  bootError: string | null;
  query: string;
  results: SearchResult[];
  response: SearchResponse | null;
  selected: number;
  mode: Mode;
  actionsOpen: boolean;
  actionIndex: number;
  settings: Settings | null;
  status: IndexStatus | null;
  info: AppInfo | null;
  recent: RecentQuery[];
  history: HistoryEntry[];
  browserHistory: SearchResult[];
  toast: Toast | null;
  confirm: PendingConfirm | null;
  settingsSection: string;
  saveState: "idle" | "saving" | "saved" | "error";
  focusToken: number;
  update: UpdateCheck | null;
  updatePhase: "idle" | "checking" | "downloading" | "installing" | "error";
  updateProgress: UpdateProgress | null;
  updateError: string | null;

  boot: () => Promise<void>;
  setQuery: (query: string) => void;
  searchNow: (query?: string) => Promise<void>;
  refreshRecent: () => Promise<void>;
  refreshStatus: () => Promise<void>;
  move: (delta: number) => void;
  select: (index: number) => void;
  openActions: () => void;
  closeActions: () => void;
  selectAction: (index: number) => void;
  moveAction: (delta: number) => void;
  execute: (actionId?: string, confirmed?: boolean) => Promise<void>;
  cancelConfirm: () => void;
  openSettings: (section?: string) => void;
  openHistory: () => void;
  loadBrowserHistory: () => Promise<void>;
  openItem: (itemId: string, action?: string) => Promise<void>;
  closeOverlay: () => void;
  selectRecent: (query: string) => void;
  clearHistory: () => Promise<void>;
  resetUsage: () => Promise<void>;
  updateSettings: (patch: Partial<Settings>) => void;
  flushSettings: () => Promise<void>;
  finishOnboarding: (options: {
    fileIndex: boolean;
    launchAtLogin: boolean;
  }) => Promise<void>;
  rebuildIndex: () => Promise<void>;
  checkUpdate: (silent?: boolean) => Promise<void>;
  installUpdate: () => Promise<void>;
  notify: (text: string, tone?: "ok" | "error") => void;
  dismissToast: () => void;
  onShown: () => void;
  resetAfterOpen: () => void;
}

let searchTimer: ReturnType<typeof setTimeout> | null = null;
let saveTimer: ReturnType<typeof setTimeout> | null = null;
let toastTimer: ReturnType<typeof setTimeout> | null = null;
let searchSeq = 0;
let autoChecked = false;

function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

export const useApp = create<AppStore>()((set, get) => ({
  ready: false,
  bootError: null,
  query: "",
  results: [],
  response: null,
  selected: 0,
  mode: "search",
  actionsOpen: false,
  actionIndex: 0,
  settings: null,
  status: null,
  info: null,
  recent: [],
  history: [],
  browserHistory: [],
  toast: null,
  confirm: null,
  settingsSection: "general",
  saveState: "idle",
  focusToken: 0,
  update: null,
  updatePhase: "idle",
  updateProgress: null,
  updateError: null,

  boot: async () => {
    try {
      const [settings, status, info, recent] = await Promise.all([
        call<Settings>("get_settings"),
        call<IndexStatus>("get_index_status"),
        call<AppInfo>("get_app_info"),
        call<RecentQuery[]>("get_recent_queries", { limit: 8 }),
      ]);
      set({
        settings,
        status,
        info,
        recent,
        ready: true,
        mode: settings.onboarding_done ? "search" : "onboarding",
      });
      if (settings.onboarding_done) {
        await get().searchNow("");
      }
      if (settings.check_updates && !autoChecked) {
        autoChecked = true;
        // Let the first paint and the index settle before the one network call.
        setTimeout(() => void get().checkUpdate(true), 1200);
      }
    } catch (error) {
      set({ ready: true, bootError: errorText(error) });
    }
  },

  setQuery: (query) => {
    const settings = get().settings;
    set({ query, selected: 0, actionIndex: 0, actionsOpen: false });
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(
      () => {
        searchTimer = null;
        void get().searchNow(query);
      },
      Math.max(30, settings?.debounce_ms ?? 50),
    );
  },

  searchNow: async (query) => {
    const target = query ?? get().query;
    const seq = (searchSeq += 1);
    try {
      const response = await call<SearchResponse>("search", { query: target });
      if (seq !== searchSeq) return;
      set({
        response,
        results: response.results,
        selected: 0,
        actionIndex: 0,
      });
    } catch (error) {
      if (seq === searchSeq) {
        get().notify(`Search failed: ${errorText(error)}`, "error");
      }
    }
  },

  refreshRecent: async () => {
    try {
      const recent = await call<RecentQuery[]>("get_recent_queries", { limit: 8 });
      set({ recent });
    } catch {
      // Suggestions are non-critical; keep the last known list.
    }
  },

  refreshStatus: async () => {
    try {
      const status = await call<IndexStatus>("get_index_status");
      set({ status });
      if (get().query === "" && get().results.length === 0) {
        await get().searchNow("");
      }
    } catch {
      // Ignore transient status failures.
    }
  },

  checkUpdate: async (silent = false) => {
    const phase = get().updatePhase;
    if (phase === "checking" || phase === "downloading" || phase === "installing") {
      return;
    }
    set({ updatePhase: "checking", updateError: null, updateProgress: null });
    try {
      const update = await call<UpdateCheck>("check_for_update", {});
      set({ update, updatePhase: "idle", updateError: null });
      if (update.available) {
        get().notify(
          `Flint ${update.latest} is ready — Settings → About to install`,
          "ok",
        );
      } else if (!silent) {
        get().notify("Flint is up to date", "ok");
      }
    } catch (error) {
      // A silent launch check must not interrupt what the user is doing.
      set({ updatePhase: "error", updateError: errorText(error) });
      if (!silent) get().notify(errorText(error), "error");
    }
  },

  installUpdate: async () => {
    const update = get().update;
    if (!update?.available || get().updatePhase === "downloading") return;
    set({
      updatePhase: "downloading",
      updateProgress: { received: 0, total: update.size },
      updateError: null,
    });
    try {
      await call("install_update", {
        url: update.url,
        sha256: update.sha256,
        size: update.size,
      });
      // The backend quits as the installer takes over; nothing to do here.
    } catch (error) {
      set({ updatePhase: "error", updateError: errorText(error) });
      get().notify(errorText(error), "error");
    }
  },

  move: (delta) => {
    const { results, selected, actionsOpen, actionIndex } = get();
    if (actionsOpen) {
      const actions = results[selected]?.actions ?? [];
      if (actions.length === 0) return;
      const next = (actionIndex + delta + actions.length) % actions.length;
      set({ actionIndex: next });
      return;
    }
    if (results.length === 0) return;
    set({ selected: (selected + delta + results.length) % results.length });
  },

  select: (index) => {
    const count = get().results.length;
    if (count === 0) return;
    set({ selected: Math.max(0, Math.min(index, count - 1)), actionIndex: 0 });
  },

  openActions: () => {
    const result = get().results[get().selected];
    if (!result || result.actions.length === 0) return;
    set({ actionsOpen: true, actionIndex: 0 });
  },

  closeActions: () => set({ actionsOpen: false }),
  selectAction: (index) => set({ actionIndex: index }),

  moveAction: (delta) => {
    const result = get().results[get().selected];
    if (!result) return;
    const count = result.actions.length;
    if (count === 0) return;
    set({ actionIndex: (get().actionIndex + delta + count) % count });
  },

  execute: async (actionId, confirmed = false) => {
    const state = get();
    const result = state.results[state.selected];
    if (!result) return;

    // A suggestion is a completion, not a row with a backend target: adopt its
    // text as the query and search for it.
    if (result.kind === "suggestion") {
      set({ query: result.title, selected: 0, actionsOpen: false, actionIndex: 0 });
      await get().searchNow(result.title);
      return;
    }

    // An explicitly requested action that the row does not offer should do
    // nothing, not silently fall back to "open".
    const action = actionId
      ? result.actions.find((candidate) => candidate.id === actionId)
      : (result.actions[state.actionIndex] ?? result.actions[0]);
    if (!action) return;

    const needsConfirmation =
      action.destructive || (result.confirm !== null && action.id === "open");
    if (needsConfirmation && !confirmed) {
      set({
        confirm: {
          actionId: action.id,
          title: result.title,
          body: result.confirm ?? "This action can't be undone.",
          label: action.label,
          destructive: action.destructive,
        },
      });
      return;
    }

    set({ confirm: null });
    try {
      const response = await call<ActionResult>("perform_action", {
        itemId: result.id,
        action: action.id,
        query: state.query,
        confirmed,
      });

      if (!response.ok) {
        get().notify(response.message, "error");
        return;
      }

      if (response.refresh) {
        await get().searchNow(state.query);
        await get().refreshStatus();
      }

      if (response.close_window) {
        get().resetAfterOpen();
        await call("hide_window");
      } else {
        // The action list can change after a run (Pin becomes Unpin), so the
        // panel closes instead of showing a stale set.
        set({ actionsOpen: false });
        if (response.message) get().notify(response.message, "ok");
      }
    } catch (error) {
      get().notify(errorText(error), "error");
    }
  },

  cancelConfirm: () => set({ confirm: null }),

  openSettings: (section) =>
    set({
      mode: "settings",
      settingsSection: section ?? get().settingsSection,
      actionsOpen: false,
      confirm: null,
    }),

  openHistory: () => {
    set({ mode: "history", actionsOpen: false, confirm: null });
    void (async () => {
      try {
        const [history, recent] = await Promise.all([
          call<HistoryEntry[]>("get_history", { limit: 40 }),
          call<RecentQuery[]>("get_recent_queries", { limit: 8 }),
        ]);
        set({ history, recent });
      } catch {
        // Keep whatever list is already loaded.
      }
    })();
  },

  loadBrowserHistory: async () => {
    try {
      const browserHistory = await call<SearchResult[]>("get_browser_history", {
        limit: 80,
      });
      set({ browserHistory });
    } catch {
      // The browser provider can be off; keep the last list.
    }
  },

  openItem: async (itemId, action = "open") => {
    try {
      const response = await call<ActionResult>("perform_action", {
        itemId,
        action,
        query: "",
        confirmed: false,
      });
      if (!response.ok) {
        get().notify(response.message, "error");
        return;
      }
      if (response.close_window) {
        get().resetAfterOpen();
        await call("hide_window");
      }
    } catch (error) {
      get().notify(errorText(error), "error");
    }
  },

  closeOverlay: () => {
    const { confirm, mode, actionsOpen } = get();
    if (confirm) {
      set({ confirm: null });
      return;
    }
    if (mode !== "search") {
      set({ mode: "search", focusToken: get().focusToken + 1 });
      return;
    }
    if (actionsOpen) {
      set({ actionsOpen: false });
      return;
    }
    void call("hide_window");
  },

  selectRecent: (query) => {
    set({
      mode: "search",
      query,
      actionsOpen: false,
      focusToken: get().focusToken + 1,
    });
    void get().searchNow(query);
  },

  clearHistory: async () => {
    try {
      await call("clear_history");
      set({ history: [], recent: [] });
      get().notify("History cleared", "ok");
    } catch (error) {
      get().notify(errorText(error), "error");
    }
  },

  resetUsage: async () => {
    try {
      await call("reset_usage");
      await get().searchNow(get().query);
      get().notify("Usage ranking reset", "ok");
    } catch (error) {
      get().notify(errorText(error), "error");
    }
  },

  updateSettings: (patch) => {
    const current = get().settings;
    if (!current) return;
    const next = { ...current, ...patch };
    set({ settings: next, saveState: "saving" });
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      void get().flushSettings();
    }, 400);
  },

  flushSettings: async () => {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    const snapshot = get().settings;
    if (!snapshot) return;
    try {
      const response = await call<SettingsSaveResult>("save_settings", {
        settings: snapshot,
      });
      if (get().settings === snapshot) {
        set({ settings: response.settings, saveState: "saved" });
      }
      if (response.warning) {
        get().notify(response.warning, "error");
      }
      if (response.index_rebuild) {
        setTimeout(() => void get().refreshStatus(), 600);
      }
    } catch (error) {
      set({ saveState: "error" });
      get().notify(errorText(error), "error");
    }
  },

  finishOnboarding: async ({ fileIndex, launchAtLogin }) => {
    const current = get().settings;
    if (current) {
      const next: Settings = {
        ...current,
        file_index_enabled: fileIndex,
        launch_at_login: launchAtLogin,
        onboarding_done: true,
      };
      set({ settings: next });
      try {
        const response = await call<SettingsSaveResult>("save_settings", {
          settings: next,
        });
        set({ settings: response.settings, saveState: "saved" });
        if (response.warning) get().notify(response.warning, "error");
      } catch (error) {
        get().notify(errorText(error), "error");
      }
    }
    set({ mode: "search", focusToken: get().focusToken + 1 });
    await get().searchNow("");
  },

  rebuildIndex: async () => {
    try {
      const status = await call<IndexStatus>("rebuild_index");
      set({ status });
      get().notify("Rebuilding the index…", "ok");
    } catch (error) {
      get().notify(errorText(error), "error");
    }
  },

  notify: (text, tone = "ok") => {
    const id = Date.now() + Math.random();
    set({ toast: { id, text, tone } });
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      if (get().toast?.id === id) set({ toast: null });
    }, 2600);
  },

  dismissToast: () => set({ toast: null }),

  onShown: () => {
    // Keep the last painted rows until the fresh answer lands: blanking the
    // list for a frame is what made the launcher flash on every open.
    set({
      mode: "search",
      query: "",
      selected: 0,
      actionsOpen: false,
      actionIndex: 0,
      confirm: null,
      focusToken: get().focusToken + 1,
    });
    void get().searchNow("");
    void get().refreshRecent();
  },

  resetAfterOpen: () => {
    set({
      query: "",
      results: [],
      response: null,
      selected: 0,
      actionsOpen: false,
      actionIndex: 0,
      mode: "search",
      focusToken: get().focusToken + 1,
    });
  },
}));
