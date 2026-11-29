import { useApp } from "../store/app";
import { formatCount } from "../lib/format";
import type { IndexStatus, SearchResponse } from "../lib/types";
import { Keycap } from "./Keycap";

interface Props {
  response: SearchResponse | null;
  status: IndexStatus | null;
  privateMode: boolean;
  resultCount: number;
}

/**
 * The footer teaches the shortcuts that actually exist for the selected row.
 * A row with no "properties" action should not advertise Alt+Enter, so the
 * legend is derived from the backend's action list rather than hardcoded.
 */
export function Footer({ response, status, privateMode, resultCount }: Props) {
  const result = useApp((state) => state.results[state.selected]);
  const actions = result?.actions ?? [];

  const shortcutFor = (id: string, fallback: string) => {
    const action = actions.find((item) => item.id === id);
    return action ? { key: fallback, label: action.label } : null;
  };

  const extra = [
    shortcutFor("reveal", "Ctrl+↵"),
    shortcutFor("properties", "Alt+↵"),
    shortcutFor("copy_path", "Ctrl+C") ??
      shortcutFor("copy_name", "Ctrl+C") ??
      shortcutFor("copy_url", "Ctrl+C") ??
      shortcutFor("copy_result", "Ctrl+C"),
  ].filter(Boolean) as { key: string; label: string }[];

  // "Enter" should say what it will actually do for this row.
  const primary = actions.find((action) => action.id === "open") ?? actions[0];
  const enterVerb = primary
    ? primary.label
        .toLowerCase()
        .replace(/^(copy|paste|open|search|start|save|cancel)\b.*$/, "$1")
    : "open";

  const shortLabel = (label: string) =>
    label
      .replace(/^Copy full path$/i, "copy path")
      .replace(/^Copy file name$/i, "copy name")
      .replace(/^Copy path$/i, "copy path")
      .replace(/^Copy URL$/i, "copy URL")
      .replace(/^Copy result$/i, "copy")
      .replace(/^Open file location$/i, "reveal")
      .replace(/^Reveal in Explorer$/i, "reveal")
      .replace(/^Properties$/i, "info")
      .toLowerCase();

  return (
    <footer className="footer">
      <div className="hints">
        <span className="hint">
          <Keycap>↑</Keycap>
          <Keycap>↓</Keycap>
          move
        </span>
        <span className="hint">
          <Keycap>↵</Keycap>
          {enterVerb}
        </span>
        <span className="hint">
          <Keycap>Tab</Keycap>
          actions
        </span>
        {extra.map((hint) => (
          <span className="hint" key={hint.key}>
            <Keycap>{hint.key}</Keycap>
            {shortLabel(hint.label)}
          </span>
        ))}
        {privateMode ? (
          <span className="hint" style={{ color: "var(--accent-text)" }}>
            private
          </span>
        ) : null}
      </div>
      <div className="perf">
        {status?.indexing ? (
          <>
            <span className="spinner" aria-hidden="true" />
            <span>indexing</span>
          </>
        ) : (
          <>
            <strong>{formatCount(status?.count ?? 0)}</strong>
            <span>items</span>
          </>
        )}
        <span className="dot" />
        <strong>{response?.took_ms ?? 0} ms</strong>
        <span className="dot" />
        <span>{resultCount} shown</span>
      </div>
    </footer>
  );
}
