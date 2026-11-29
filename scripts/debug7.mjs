import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
const measure = async (label) => {
  const r = await page.evaluate(async () => {
    const samples = [];
    for (let i = 0; i < 10; i += 1) {
      const t0 = performance.now();
      await window.__TAURI_INTERNALS__.invoke("search", { query: i % 2 ? "chrome" : "doc" });
      samples.push(performance.now() - t0);
    }
    samples.sort((a, b) => a - b);
    return { median: samples[5], min: samples[0], max: samples[9], vis: document.visibilityState };
  });
  console.log(label, JSON.stringify(r));
};
await measure("hidden:");
await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("show_window"));
await page.waitForTimeout(1200);
await measure("shown: ");
await browser.close();
