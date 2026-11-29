import { chromium } from "playwright-core";
const browser = await chromium.connectOverCDP("http://127.0.0.1:9222");
const page = browser.contexts()[0].pages()[0];
page.on("console", (m) => console.log("[console]", m.type(), m.text()));
page.on("pageerror", (e) => console.log("[pageerror]", e.message));
const input = page.locator(".search-input");
for (const q of ["24 * 7 + 3", "g fuzzy", "chrome"]) {
  await input.fill(q);
  await page.waitForTimeout(600);
  const titles = await page.locator(".row-title").allTextContents();
  console.log(JSON.stringify(q), "->", JSON.stringify(titles.slice(0, 4)));
  const toast = await page.locator(".toast").count();
  if (toast) console.log("  toast:", await page.locator(".toast").textContent());
}
const shellBg = await page.evaluate(() => {
  const el = document.querySelector(".shell");
  return el ? getComputedStyle(el).backgroundColor : "no shell";
});
console.log("shell bg", shellBg);
await browser.close();
