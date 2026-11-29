import { useEffect, useRef } from "react";
import { History, Settings2 } from "lucide-react";

import { useApp } from "../store/app";
import { Logo } from "./Logo";

export function SearchHeader() {
  const query = useApp((state) => state.query);
  const setQuery = useApp((state) => state.setQuery);
  const mode = useApp((state) => state.mode);
  const focusToken = useApp((state) => state.focusToken);
  const openSettings = useApp((state) => state.openSettings);
  const openHistory = useApp((state) => state.openHistory);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (mode !== "search") {
      inputRef.current?.blur();
      return;
    }
    const frame = requestAnimationFrame(() => {
      const input = inputRef.current;
      if (!input) return;
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
    });
    return () => cancelAnimationFrame(frame);
  }, [mode, focusToken]);

  return (
    <header className="search-header" data-tauri-drag-region>
      <div className="brand-mark">
        <Logo />
      </div>
      <input
        ref={inputRef}
        className="search-input"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        placeholder="Search the web, apps, and files…"
        aria-label="Search"
        spellCheck={false}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
      />
      <div className="header-actions">
        <button
          type="button"
          className="icon-btn"
          title="Recent searches (Ctrl+H)"
          aria-label="Recent searches"
          onClick={openHistory}
        >
          <History size={15} strokeWidth={1.7} />
        </button>
        <button
          type="button"
          className="icon-btn"
          title="Settings (Ctrl+,)"
          aria-label="Settings"
          onClick={() => openSettings()}
        >
          <Settings2 size={15} strokeWidth={1.7} />
        </button>
      </div>
    </header>
  );
}
