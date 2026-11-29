import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
const out = await page.evaluate(async () => {
  const { invoke } = window.__TAURI_INTERNALS__;
  const log = [];
  for (const q of ["24 * 7 + 3", "g fuzzy", "chrome", "ext:pdf"]) {
    const r = await invoke("search", { query: q });
    log.push({ sent: q, echoed: r.query, first: r.results[0]?.title, n: r.results.length, err: r.error });
  }
  return log;
});
console.log(JSON.stringify(out, null, 1));
await browser.close();
