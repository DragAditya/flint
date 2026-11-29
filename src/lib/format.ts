const MARKS = /\p{M}/gu;

function fold(value: string): string {
  return value.normalize("NFD").replace(MARKS, "").toLowerCase();
}

export function formatCount(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

export function relativeTime(timestamp: number): string {
  const seconds = Math.max(0, Math.floor(Date.now() / 1000) - timestamp);
  if (seconds < 45) return "just now";
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m ago`;
  if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h ago`;
  if (seconds < 604_800) return `${Math.floor(seconds / 86_400)}d ago`;
  return new Date(timestamp * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

export interface Segment {
  text: string;
  match: boolean;
}

/**
 * Splits text into highlighted segments for the query. Exact substrings win,
 * then per-token matches, then a best-effort subsequence. Diacritics are
 * folded while mapping indices back to the original string.
 */
export function splitMatch(text: string, query: string): Segment[] {
  if (!text) return [{ text: "", match: false }];
  const q = fold(query).trim();
  if (!q) return [{ text, match: false }];

  const folded = fold(text);
  const map: number[] = [];
  let foldedIndex = 0;
  for (let i = 0; i < text.length; i += 1) {
    const piece = fold(text[i]);
    for (let k = 0; k < piece.length; k += 1) {
      map[foldedIndex + k] = i;
    }
    foldedIndex += piece.length;
  }

  const ranges: Array<[number, number]> = [];
  const pushRange = (start: number, end: number) => {
    const from = map[start];
    const last = map[end - 1];
    if (from === undefined || last === undefined) return;
    ranges.push([from, last + 1]);
  };

  const tokens = q
    .split(/\s+/)
    .filter((token) => token.length > 0 && !token.includes(":"));

  if (folded.includes(q)) {
    let from = 0;
    while (ranges.length < 8) {
      const at = folded.indexOf(q, from);
      if (at === -1) break;
      pushRange(at, at + q.length);
      from = at + q.length;
    }
  } else {
    for (const token of tokens) {
      if (token.length < 2) continue;
      let from = 0;
      while (ranges.length < 8) {
        const at = folded.indexOf(token, from);
        if (at === -1) break;
        pushRange(at, at + token.length);
        from = at + token.length;
      }
    }
  }

  if (ranges.length === 0) {
    let pos = 0;
    for (const char of q) {
      if (char === " ") continue;
      const at = folded.indexOf(char, pos);
      if (at === -1) break;
      pushRange(at, at + 1);
      pos = at + 1;
    }
  }

  if (ranges.length === 0) return [{ text, match: false }];

  ranges.sort((a, b) => a[0] - b[0]);
  const merged: Array<[number, number]> = [];
  for (const range of ranges) {
    const last = merged[merged.length - 1];
    if (last && range[0] <= last[1]) {
      last[1] = Math.max(last[1], range[1]);
    } else {
      merged.push([range[0], range[1]]);
    }
  }

  const segments: Segment[] = [];
  let cursor = 0;
  for (const [start, end] of merged) {
    if (start > cursor) segments.push({ text: text.slice(cursor, start), match: false });
    segments.push({ text: text.slice(start, end), match: true });
    cursor = end;
  }
  if (cursor < text.length) segments.push({ text: text.slice(cursor), match: false });
  return segments;
}
