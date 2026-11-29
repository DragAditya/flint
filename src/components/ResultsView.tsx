import { useEffect, useRef } from "react";

import type { IndexStatus, RecentQuery, SearchResponse, SearchResult } from "../lib/types";
import { useApp } from "../store/app";
import { ResultRow } from "./ResultRow";

interface Props {
  query: string;
  results: SearchResult[];
  response: SearchResponse | null;
  status: IndexStatus | null;
  recent: RecentQuery[];
  selected: number;
  onExample: (query: string) => void;
}

const EXAMPLES = [
  "chrome",
  "ext:pdf",
  "modified:today",
  "folder:downloads",
  "24 * 7",
  "g keyboard shortcuts",
];

type Group = "web" | "local" | "calc" | "answer" | "clip" | "tools" | "emoji";

function groupOf(kind: SearchResult["kind"]): Group {
  if (kind === "calculator") return "calc";
  if (kind === "web" || kind === "alias") return "web";
  if (kind === "answer" || kind === "suggestion") return "answer";
  if (kind === "clipboard") return "clip";
  if (kind === "note" || kind === "snippet" || kind === "reminder") return "tools";
  if (kind === "emoji") return "emoji";
  return "local";
}

function groupLabel(
  group: Group,
  seen: number,
  rows: Array<{ result: SearchResult }>,
): string {
  if (group === "web") return seen > 0 ? "More web results" : "Web";
  if (group === "calc") return "Calculator";
  if (group === "answer") return "Answer";
  if (group === "clip") return "Clipboard";
  if (group === "emoji") return "Emoji";
  if (group === "tools") {
    // The row's own source names the tool, so a timer is not filed under notes.
    switch (rows[0]?.result.source) {
      case "Timer":
        return "Timer";
      case "Reminder":
        return "Reminders";
      case "Snippet":
        return "Snippets";
      case "Note":
        return "Notes";
      default:
        return "Tools";
    }
  }
  return seen > 0 ? "More on this PC" : "On this PC";
}

/**
 * The hint under each section comes from the row's real primary action, so a
 * copy-only row never claims Enter will open anything.
 */
function groupNote(
  group: Group,
  rows: Array<{ result: SearchResult }>,
): string {
  const primary = rows[0]?.result.actions.find((action) => action.id === "open");
  const label = primary?.label.toLowerCase() ?? "";
  if (label.startsWith("copy")) return "Enter copies";
  if (label.startsWith("paste")) return "Enter pastes";
  if (label.startsWith("start")) return "Enter starts";
  if (label.startsWith("save")) return "Enter saves";
  if (group === "web") return "Enter opens the browser";
  if (label.startsWith("cancel")) return "Enter cancels";
  return "Enter opens";
}

interface Section {
  group: Group;
  rows: Array<{ result: SearchResult; index: number }>;
}

function sectionize(results: SearchResult[]): Section[] {
  const sections: Section[] = [];
  results.forEach((result, index) => {
    const group = groupOf(result.kind);
    const last = sections[sections.length - 1];
    if (last && last.group === group) {
      last.rows.push({ result, index });
    } else {
      sections.push({ group, rows: [{ result, index }] });
    }
  });
  return sections;
}

export function ResultsView({
  query,
  results,
  response,
  status,
  recent,
  selected,
  onExample,
}: Props) {
  const listRef = useRef<HTMLDivElement>(null);
  const webFallback = useApp((state) => state.settings?.web_fallback ?? true);

  useEffect(() => {
    listRef.current
      ?.querySelector(`[data-index="${selected}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const indexing = status?.indexing ?? false;
  const emptyQuery = query.trim().length === 0;
  const noResults = results.length === 0;
  const sections = sectionize(results);

  return (
    <div className="results" ref={listRef} role="listbox" aria-label="Results">
      {response?.error ? <div className="notice">{response.error}</div> : null}

      {noResults ? (
        <div className="empty">
          {indexing ? (
            <div className="indexing">
              <span className="spinner" aria-hidden="true" />
              Building the index…
            </div>
          ) : emptyQuery ? (
            <>
              <div className="empty-title">Nothing indexed yet</div>
              <div className="empty-text">
                {status?.errors.length
                  ? status.errors[0]
                  : "Flint reads your Start Menu and known folders. If this stays empty, rebuild the index from Settings → Indexing."}
              </div>
              <div className="examples">
                {EXAMPLES.slice(0, 4).map((example) => (
                  <button
                    key={example}
                    type="button"
                    className="example"
                    onClick={() => onExample(example)}
                  >
                    {example}
                  </button>
                ))}
              </div>
            </>
          ) : (
            <>
              <div className="empty-title">No matches for “{query.trim()}”</div>
              <div className="empty-text">
                Try fewer words, a different spelling, or an operator like{" "}
                <code>ext:pdf</code>.{" "}
                {webFallback ? (
                  <>
                    Press <b>Enter</b> to search the web instead.
                  </>
                ) : (
                  <>Web fallback is off, so nothing left this PC.</>
                )}
              </div>
              <div className="examples">
                {EXAMPLES.map((example) => (
                  <button
                    key={example}
                    type="button"
                    className="example"
                    onClick={() => onExample(example)}
                  >
                    {example}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      ) : emptyQuery ? (
        <>
          <div className="list-label">
            <span>Top picks</span>
            <span className="label-note">
              {recent.length > 0 ? "ranked by use" : "ranked"}
            </span>
          </div>
          {results.map((result, index) => (
            <ResultRow
              key={result.id}
              result={result}
              index={index}
              query={query}
              selected={index === selected}
            />
          ))}
        </>
      ) : (
        sections.map((section, sectionIndex) => (
          <div className="section" key={`${section.group}-${section.rows[0].index}`}>
            <div className="list-label">
              <span>
                {groupLabel(
                  section.group,
                  sections
                    .slice(0, sectionIndex)
                    .filter((earlier) => earlier.group === section.group).length,
                  section.rows,
                )}
              </span>
              <span className="label-note">
                {groupNote(section.group, section.rows)}
              </span>
            </div>
            {section.rows.map(({ result, index }) => (
              <ResultRow
                key={result.id}
                result={result}
                index={index}
                query={query}
                selected={index === selected}
              />
            ))}
          </div>
        ))
      )}
    </div>
  );
}
