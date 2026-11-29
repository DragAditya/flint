import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
page.on("console", (m) => console.log("[c]", m.type(), m.text().slice(0, 200)));
await page.evaluate(() => {
  const original = window.__TAURI_INTERNALS__.invoke;
  window.__TAURI_INTERNALS__.invoke = (cmd, args, opts) => {
    const p = original(cmd, args, opts);
    if (cmd === "search") {
      console.log("invoke search", JSON.stringify(args));
      p.then((r) => console.log("resolved search", JSON.stringify(args), r.results.length, r.results[0]?.title)).catch((e) => console.log("search error", String(e)));
    }
    return p;
  };
});
const input = page.locator(".search-input");
await input.fill("chrome");
await page.waitForTimeout(600);
await input.fill("24 * 7 + 3");
await page.waitForTimeout(900);
console.log("dom titles:", JSON.stringify((await page.locator(".row-title").allTextContents()).slice(0,3)));
await browser.close();
