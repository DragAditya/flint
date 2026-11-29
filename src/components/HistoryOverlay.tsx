import { useEffect, useState } from "react";
import { Globe2, History, Trash2, X } from "lucide-react";

import { relativeTime } from "../lib/format";
import { useApp } from "../store/app";
import { Keycap } from "./Keycap";

type Tab = "searches" | "browser";

export function HistoryOverlay() {
  const closeOverlay = useApp((state) => state.closeOverlay);
  const recent = useApp((state) => state.recent);
  const history = useApp((state) => state.history);
  const browserHistory = useApp((state) => state.browserHistory);
  const loadBrowserHistory = useApp((state) => state.loadBrowserHistory);
  const openItem = useApp((state) => state.openItem);
  const selectRecent = useApp((state) => state.selectRecent);
  const clearHistory = useApp((state) => state.clearHistory);
  const providerOn = useApp((state) => state.settings?.providers.browser ?? true);
  const [tab, setTab] = useState<Tab>("searches");

  useEffect(() => {
    if (tab === "browser" && providerOn) void loadBrowserHistory();
  }, [tab, providerOn, loadBrowserHistory]);

  return (
    <div className="overlay" role="dialog" aria-label="History">
      <div className="overlay-head">
        <div>
          <div className="overlay-title">History</div>
          <div className="overlay-sub">
            {tab === "searches"
              ? "queries you ran in Flint"
              : "read-only, from your local browser profiles"}
          </div>
        </div>
        <div className="spacer" />
        <button
          type="button"
          className="icon-btn"
          onClick={closeOverlay}
          title="Close (Esc)"
          aria-label="Close"
        >
          <X size={15} strokeWidth={1.8} />
        </button>
      </div>

      <div className="tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "searches"}
          className={tab === "searches" ? "tab active" : "tab"}
          onClick={() => setTab("searches")}
        >
          <History size={13} strokeWidth={1.8} />
          Searches
          <span className="tab-count">{recent.length}</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "browser"}
          className={tab === "browser" ? "tab active" : "tab"}
          onClick={() => setTab("browser")}
        >
          <Globe2 size={13} strokeWidth={1.8} />
          Browser
          <span className="tab-count">{browserHistory.length}</span>
        </button>
      </div>

      <div className="history-body">
        {tab === "searches" ? (
          recent.length === 0 && history.length === 0 ? (
            <div className="empty">
              <div className="empty-title">Nothing here yet</div>
              <div className="empty-text">
                Searches you run are added here unless private mode is on.
              </div>
            </div>
          ) : (
            recent.map((entry) => (
              <button
                key={`q-${entry.query}`}
                type="button"
                className="history-item"
                onClick={() => selectRecent(entry.query)}
              >
                <History size={13} strokeWidth={1.7} style={{ color: "var(--faint)" }} />
                <span className="history-query">{entry.query}</span>
                <span className="history-meta">
                  {entry.count}× · {relativeTime(entry.last_used)}
                </span>
              </button>
            ))
          )
        ) : !providerOn ? (
          <div className="empty">
            <div className="empty-title">Browser provider is off</div>
            <div className="empty-text">
              Turn it on in Settings → Providers to search history and bookmarks
              from Chrome, Brave, Edge, Firefox, and other installed browsers.
            </div>
          </div>
        ) : browserHistory.length === 0 ? (
          <div className="empty">
            <div className="empty-title">No browser history found</div>
            <div className="empty-text">
              Flint reads the local profile databases of Chromium browsers and
              Firefox. Open a few pages, then reopen this panel.
            </div>
          </div>
        ) : (
          browserHistory.map((entry) => (
            <button
              key={entry.id}
              type="button"
              className="site-row"
              onClick={() => void openItem(entry.id)}
              title={entry.path ?? entry.title}
            >
              <span className="site-dot" style={{ color: entry.icon_color }}>
                {entry.icon_text}
              </span>
              <span className="site-text">
                <span className="site-title">{entry.title}</span>
                <span className="site-url">{entry.subtitle || entry.path}</span>
              </span>
              <span className="site-source">{entry.source}</span>
            </button>
          ))
        )}
      </div>

      <div className="history-foot">
        <span className="hint">
          <Keycap>Esc</Keycap>
          back
        </span>
        {tab === "searches" ? (
          <button
            type="button"
            className="btn sm danger"
            onClick={() => void clearHistory()}
            disabled={recent.length === 0 && history.length === 0}
          >
            <Trash2 size={12} strokeWidth={1.9} />
            Clear history
          </button>
        ) : (
          <span className="hint">Flint never writes to a browser profile</span>
        )}
      </div>
    </div>
  );
}
