import { useEffect, useState } from "react";

import { call, isTauri } from "./api";

/** Session cache: paths are stable, artwork rarely changes mid-session. */
const cache = new Map<string, string | null>();
const inflight = new Map<string, Promise<string | null>>();

/**
 * Shell artwork is expensive to extract and the list asks for a whole screen
 * of it at once. Two at a time keeps the window responsive while the rest of
 * the rows keep their monogram until their turn.
 */
const MAX_PARALLEL = 2;
let running = 0;
const waiting: Array<() => void> = [];

function acquire(): Promise<void> {
  if (running < MAX_PARALLEL) {
    running += 1;
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    waiting.push(() => {
      running += 1;
      resolve();
    });
  });
}

function release() {
  running = Math.max(0, running - 1);
  waiting.shift()?.();
}

async function fetchIcon(path: string): Promise<string | null> {
  const hit = cache.get(path);
  if (hit !== undefined) return hit;
  const active = inflight.get(path);
  if (active) return active;

  const request = (async () => {
    await acquire();
    try {
      const data = await call<string | null>("icon_data", { path }).catch(() => null);
      cache.set(path, data);
      return data;
    } finally {
      release();
      inflight.delete(path);
    }
  })();

  inflight.set(path, request);
  return request;
}

/**
 * Resolves a row's real artwork after paint. Rows whose path has no artwork
 * (web results, emoji, answers) simply keep their glyph.
 */
export function useIcon(path: string | null | undefined): string | null {
  const [data, setData] = useState<string | null>(() =>
    path ? cache.get(path) ?? null : null,
  );

  useEffect(() => {
    if (!path || !isTauri) {
      setData(null);
      return;
    }
    const hit = cache.get(path);
    if (hit) {
      setData(hit);
      return;
    }
    setData(null);
    let live = true;
    // Let typing settle before asking the shell for pictures.
    const timer = setTimeout(() => {
      void fetchIcon(path).then((value) => {
        if (live) setData(value);
      });
    }, 90);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [path]);

  return data;
}
