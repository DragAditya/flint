import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
await page.evaluate(() => {
  const store = window.__FLINT__;
  const orig = store.getState().searchNow;
  store.setState({
    searchNow: async (q) => {
      const target = q ?? store.getState().query;
      const t0 = performance.now();
      const r = await orig(q);
      console.log("SEARCH", JSON.stringify(target), "→", JSON.stringify(store.getState().results[0]?.title), Math.round(performance.now() - t0) + "ms", "storeQuery=" + store.getState().query);
      return r;
    },
  });
});
page.on("console", (m) => { if (m.text().startsWith("SEARCH")) console.log("[page]", m.text()); });
const input = page.locator(".search-input");
for (const q of ["chrome", "24 * 7 + 3", "g fuzzy", "chrome", "doc"]) {
  await input.fill(q);
  await page.waitForTimeout(600);
}
await browser.close();
