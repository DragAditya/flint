import { useCallback, useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";

import { ActionPanel } from "./components/ActionPanel";
import { Footer } from "./components/Footer";
import { HistoryOverlay } from "./components/HistoryOverlay";
import { Onboarding } from "./components/Onboarding";
import { ResultsView } from "./components/ResultsView";
import { SearchHeader } from "./components/SearchHeader";
import { SettingsOverlay } from "./components/SettingsOverlay";
import { ConfirmDialog, ToastLayer } from "./components/ui";
import { isTauri } from "./lib/api";
import { isRecording, matchesShortcut } from "./lib/keys";
import { useApp } from "./store/app";

const MOTION = {
  full: { duration: 0.18, ease: [0.22, 1, 0.36, 1] as const },
  subtle: { duration: 0.1, ease: [0.22, 1, 0.36, 1] as const },
  off: { duration: 0 },
} as const;

type MotionKey = keyof typeof MOTION;

/** Replays the panel's opening animation without remounting the tree. */
function replayEntrance() {
  const shell = document.querySelector(".shell");
  if (!shell) return;
  shell.classList.remove("launcher-exit");
  shell.classList.remove("launcher-enter");
  void (shell as HTMLElement).offsetWidth;
  shell.classList.add("launcher-enter");
}

/** The backend keeps the window alive for one closing shape, then hides it. */
function playExit() {
  document.querySelector(".shell")?.classList.add("launcher-exit");
}

export default function App() {
  const ready = useApp((state) => state.ready);
  const bootError = useApp((state) => state.bootError);
  const mode = useApp((state) => state.mode);
  const settings = useApp((state) => state.settings);
  const query = useApp((state) => state.query);
  const results = useApp((state) => state.results);
  const response = useApp((state) => state.response);
  const status = useApp((state) => state.status);
  const info = useApp((state) => state.info);
  const recent = useApp((state) => state.recent);
  const selected = useApp((state) => state.selected);
  const actionsOpen = useApp((state) => state.actionsOpen);
  const actionIndex = useApp((state) => state.actionIndex);

  const boot = useApp((state) => state.boot);
  const setQuery = useApp((state) => state.setQuery);
  const move = useApp((state) => state.move);
  const openActions = useApp((state) => state.openActions);
  const closeActions = useApp((state) => state.closeActions);
  const selectAction = useApp((state) => state.selectAction);
  const execute = useApp((state) => state.execute);
  const openSettings = useApp((state) => state.openSettings);
  const openHistory = useApp((state) => state.openHistory);
  const closeOverlay = useApp((state) => state.closeOverlay);
  const refreshStatus = useApp((state) => state.refreshStatus);
  const onShown = useApp((state) => state.onShown);
  const notify = useApp((state) => state.notify);
  const flushSettings = useApp((state) => state.flushSettings);

  const booted = useRef(false);
  if (!booted.current) {
    booted.current = true;
    // Debug surface for the CDP verification harness in scripts/verify.mjs.
    (window as unknown as Record<string, unknown>).__FLINT__ = useApp;
    void boot();
  }

  // ---- theme + layout variables -------------------------------------------
  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    root.dataset.theme = settings.theme;
    root.dataset.density = settings.density;
    root.dataset.motion = settings.motion;
    root.style.setProperty("--accent", settings.accent);
    root.style.setProperty("--panel-opacity", String(settings.opacity));
    root.style.setProperty("--font-size", `${settings.font_size}px`);
    root.style.setProperty("--icon-size", `${settings.icon_size}px`);
    root.style.setProperty("--radius", `${settings.corner_radius}px`);
    root.style.setProperty("--reveal-duration", `${settings.reveal_ms}ms`);
    root.dataset.reveal = settings.reveal;
    root.dataset.shadow = settings.window_shadow;
  }, [settings]);

  // ---- native events -------------------------------------------------------
  useEffect(() => {
    if (!isTauri) return;
    let unlisten: Array<() => void> = [];
    let cancelled = false;

    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const handlers: Array<[string, (event: { payload: unknown }) => void]> = [
        [
          "launcher-shown",
          () => {
            onShown();
            replayEntrance();
          },
        ],
        ["launcher-hide", playExit],
        [
          "update-progress",
          (event) => {
            const payload = event.payload as { received: number; total: number };
            useApp.setState({ updateProgress: payload, updatePhase: "downloading" });
          },
        ],
        [
          "update-installing",
          () => useApp.setState({ updatePhase: "installing", updateProgress: null }),
        ],
        ["focus-input", () => useApp.setState({ focusToken: Date.now() })],
        ["open-settings", () => openSettings()],
        ["index-status", () => void refreshStatus()],
        [
          "set-query",
          (event) => {
            const text = String(event.payload ?? "");
            if (!text.trim()) return;
            setQuery(text);
            void useApp.getState().searchNow(text);
          },
        ],
        [
          "selection-empty",
          () => notify("No selected text found. Select text first, then press the key.", "error"),
        ],
        [
          "online-ready",
          (event) => {
            if (String(event.payload ?? "") === useApp.getState().query.trim()) {
              void useApp.getState().searchNow();
            }
          },
        ],
        [
          "reminder-due",
          (event) => notify(`Reminder: ${String(event.payload ?? "")}`, "ok"),
        ],
        [
          "timer-due",
          (event) => notify(`Timer finished: ${String(event.payload ?? "")}`, "ok"),
        ],
      ];
      const registered = await Promise.all(
        handlers.map(([event, handler]) => listen(event, handler)),
      );
      if (cancelled) {
        registered.forEach((off) => off());
        return;
      }
      unlisten = registered;
    })();

    return () => {
      cancelled = true;
      unlisten.forEach((off) => off());
    };
  }, [onShown, openSettings, refreshStatus, notify, setQuery]);

  // ---- global hotkey hint on first show -----------------------------------
  useEffect(() => {
    if (!isTauri) return;
    let stop = false;
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const off = await listen<{ message: string }>("hotkey-warning", (event) => {
        if (!stop) notify(event.payload.message, "error");
      });
      if (stop) off();
    })();
    return () => {
      stop = true;
    };
  }, [notify]);

  // ---- persistence on unload ----------------------------------------------
  useEffect(() => {
    const handler = () => {
      void flushSettings();
    };
    window.addEventListener("beforeunload", handler);
    return () => window.removeEventListener("beforeunload", handler);
  }, [flushSettings]);

  // ---- keyboard map --------------------------------------------------------
  const handleKey = useCallback(
    (event: KeyboardEvent) => {
      if (isRecording()) return;
      const shortcuts = settings?.shortcuts;
      const modal = Boolean(useApp.getState().confirm);

      if (modal) {
        if (event.key === "Escape") {
          event.preventDefault();
          useApp.getState().cancelConfirm();
        }
        return;
      }

      if (event.key === "Escape") {
        if (!shortcuts || matchesShortcut(event, shortcuts.close)) {
          event.preventDefault();
          closeOverlay();
        }
        return;
      }

      if (mode !== "search") return;

      if (shortcuts && matchesShortcut(event, shortcuts.settings)) {
        event.preventDefault();
        openSettings();
        return;
      }
      if (shortcuts && matchesShortcut(event, shortcuts.history)) {
        event.preventDefault();
        openHistory();
        return;
      }

      if (event.key === "ArrowDown" && (!event.altKey || actionsOpen)) {
        event.preventDefault();
        move(1);
        return;
      }
      if (event.key === "ArrowUp" && (!event.altKey || actionsOpen)) {
        event.preventDefault();
        move(-1);
        return;
      }
      if (event.key === "Tab") {
        event.preventDefault();
        if (actionsOpen) closeActions();
        else openActions();
        return;
      }
      if (event.altKey && event.key === "Enter") {
        event.preventDefault();
        void execute("properties");
        return;
      }
      if (event.key === "Enter" && !event.ctrlKey && !event.altKey) {
        event.preventDefault();
        void execute();
        return;
      }
      if (event.ctrlKey && event.key === "Enter") {
        event.preventDefault();
        void execute("reveal");
        return;
      }
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "e") {
        event.preventDefault();
        void execute("reveal");
        return;
      }
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c") {
        event.preventDefault();
        void execute("copy_path");
        return;
      }
    },
    [
      settings,
      mode,
      actionsOpen,
      closeOverlay,
      openSettings,
      openHistory,
      move,
      closeActions,
      openActions,
      execute,
    ],
  );

  useEffect(() => {
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  // ---- render --------------------------------------------------------------
  if (!ready) {
    return <div className="boot">Starting Flint…</div>;
  }

  if (bootError) {
    return (
      <div className="boot">
        <div className="boot-error">
          <b>Flint could not start.</b>
          <br />
          {bootError}
        </div>
      </div>
    );
  }

  if (!settings) {
    return <div className="boot">Loading settings…</div>;
  }

  const selectedResult = results[selected];
  const motionLevel = settings.motion as MotionKey;
  const transition = MOTION[motionLevel] ?? MOTION.full;
  const reduced = motionLevel === "off";

  return (
    <div className="shell">
      <SearchHeader />

      <div className="work-area">
        <div className="list-pane">
          <ResultsView
            query={query}
            results={results}
            response={response}
            status={status}
            recent={recent}
            selected={selected}
            onExample={(example) => {
              setQuery(example);
              void useApp.getState().searchNow(example);
            }}
          />
          <Footer
            response={response}
            status={status}
            privateMode={settings.private_mode}
            resultCount={results.length}
          />
        </div>

        <AnimatePresence>
          {actionsOpen && selectedResult ? (
            <motion.div
              initial={reduced ? false : { opacity: 0, x: 8 }}
              animate={{ opacity: 1, x: 0 }}
              exit={reduced ? undefined : { opacity: 0, x: 8 }}
              transition={transition}
              style={{ display: "flex", minHeight: 0, flex: "none" }}
            >
              <ActionPanel
                result={selectedResult}
                actions={selectedResult.actions}
                actionIndex={actionIndex}
                onSelect={selectAction}
                onRun={(id) => void execute(id)}
              />
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>

      <AnimatePresence>
        {mode === "settings" ? (
          <motion.div
            key="settings"
            initial={reduced ? false : { opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, y: 6 }}
            transition={transition}
            style={{ position: "absolute", inset: 0, zIndex: 30 }}
          >
            <SettingsOverlay />
          </motion.div>
        ) : null}

        {mode === "history" ? (
          <motion.div
            key="history"
            initial={reduced ? false : { opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, y: 6 }}
            transition={transition}
            style={{ position: "absolute", inset: 0, zIndex: 30 }}
          >
            <HistoryOverlay />
          </motion.div>
        ) : null}

        {mode === "onboarding" ? (
          <motion.div
            key="onboarding"
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={MOTION.full}
            style={{ position: "absolute", inset: 0, zIndex: 40 }}
          >
            <Onboarding info={info} />
          </motion.div>
        ) : null}
      </AnimatePresence>

      <ConfirmDialog />
      <ToastLayer />
    </div>
  );
}
