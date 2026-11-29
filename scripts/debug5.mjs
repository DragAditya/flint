import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
page.on("pageerror", (e) => console.log("[pageerror]", e.message));
const input = page.locator(".search-input");
const state = () => page.evaluate(() => {
  const s = window.__FLINT__.getState();
  return { q: s.query, n: s.results.length, first: s.results[0]?.title, took: s.response?.took_ms };
});
for (const q of ["chrome", "24 * 7 + 3", "g fuzzy", "chrome"]) {
  await input.fill(q);
  await page.waitForTimeout(500);
  console.log(JSON.stringify(q), "dom=", JSON.stringify(await input.inputValue()), "store=", JSON.stringify(await state()));
}
await browser.close();
