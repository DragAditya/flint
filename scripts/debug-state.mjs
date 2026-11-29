import { chromium } from "playwright-core";

const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
await page.waitForSelector(".shell", { timeout: 20000 });
await page.keyboard.press("Escape");
await page.waitForTimeout(300);
const input = page.locator(".search-input");
await input.click();
await input.fill("notepad");
await page.waitForTimeout(900);
const state = await page.evaluate(() => {
  const s = window.__FLINT__.getState();
  return {
    limit: s.settings?.result_limit,
    rows: s.results.slice(0, 5).map((r) => ({
      kind: r.kind,
      title: r.title,
      actions: r.actions.map((a) => a.id),
    })),
  };
});
console.log(JSON.stringify(state, null, 2));
await browser.close().catch(() => {});
