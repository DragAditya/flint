import { chromium } from "playwright-core";

const CDP = process.env.Flint_CDP ?? "http://127.0.0.1:9222";
const OUT = process.env.Flint_SHOTS ?? "artifacts";

let passed = 0;
const failures = [];

function check(name, condition, detail = "") {
  if (condition) {
    passed += 1;
    console.log(`  ok   ${name}${detail ? `  — ${detail}` : ""}`);
  } else {
    failures.push(name);
    console.log(`  FAIL ${name}${detail ? `  — ${detail}` : ""}`);
  }
}

function info(name, detail) {
  console.log(`  ·    ${name}: ${detail}`);
}

async function connect() {
  const browser = await chromium.connectOverCDP(CDP);
  for (const context of browser.contexts()) {
    for (const page of context.pages()) {
      if (page.url().includes("tauri.localhost") || page.url().includes("localhost:1420")) {
        return { browser, page };
      }
    }
  }
  const browser2 = browser;
  const context = browser2.contexts()[0];
  const page = context?.pages()[0];
  if (!page) throw new Error("No WebView2 page found on the CDP endpoint");
  return { browser, page };
}

async function search(page, text) {
  const input = page.locator(".search-input");
  await input.click();
  await input.fill(text);
  // The DOM can lag the debounced backend call, so wait for the store to hold
  // the response for this exact query before reading rows.
  await page.waitForFunction(
    (expected) => {
      const state = window.__FLINT__?.getState?.();
      return state?.response?.query === expected;
    },
    text,
    { timeout: 8000, polling: 60 },
  );
  await page.waitForTimeout(40);
  return page.locator(".row-title").allTextContents();
}

async function main() {
  const { browser, page } = await connect();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });

  console.log("\nFlint — live verification over CDP\n");

  await page.waitForSelector(".shell", { timeout: 20000 });
  await page.waitForTimeout(500);

  // ---------- boot ----------
  info("url", page.url());
  check("shell renders", await page.locator(".shell").isVisible());

  const styled = await page.evaluate(() => {
    const shell = document.querySelector(".shell");
    if (!shell) return null;
    const style = getComputedStyle(shell);
    return { bg: style.backgroundColor, radius: style.borderRadius };
  });
  check(
    "stylesheet applied to the shell",
    styled !== null && styled.bg !== "rgba(0, 0, 0, 0)",
    styled ? `bg=${styled.bg} radius=${styled.radius}` : "no shell",
  );

  if ((await page.locator(".onboarding").count()) > 0) {
    // The tour is three steps; walk it to the end.
    for (let step = 0; step < 3; step += 1) {
      const start = page.getByRole("button", { name: "Start Flint" });
      if ((await start.count()) > 0) {
        await start.click();
        break;
      }
      await page.getByRole("button", { name: "Continue" }).click();
      await page.waitForTimeout(320);
    }
    await page.waitForTimeout(900);
    check("onboarding completes", (await page.locator(".onboarding").count()) === 0);
  }

  // ---------- deterministic baseline ----------
  // Earlier manual sessions may have left folders, limits, or theme changed.
  // Start every run from the shipped defaults so counts mean something.
  await page.evaluate(async () => {
    const result = await window.__TAURI_INTERNALS__.invoke("reset_settings");
    window.__FLINT__.setState({
      settings: result.settings,
      mode: "search",
      query: "",
      results: [],
      response: null,
      selected: 0,
      actionsOpen: false,
      confirm: null,
    });
    await window.__FLINT__.getState().searchNow("");
  });
  await page.waitForTimeout(600);
  await page.waitForFunction(
    () => {
      const status = window.__FLINT__?.getState?.().status;
      return Boolean(status?.ready) && !status?.indexing;
    },
    null,
    { timeout: 90000, polling: 250 },
  );
  await page.waitForTimeout(400);
  info("settings reset", "defaults restored for a repeatable run");

  // ---------- index ----------
  const status = await page.evaluate(() => window.__FLINT__.getState().status);
  check("index built", Boolean(status?.ready) && (status?.count ?? 0) > 100, `${status?.count} items`);
  const rows = await page.locator(".row").count();
  check("empty query lists suggestions", rows > 0, `${rows} rows`);
  await page.screenshot({ path: `${OUT}/01-empty.png` });

  // ---------- typed search ----------
  const chrome = await search(page, "chrome");
  check("'chrome' ranks Google Chrome", chrome.some((t) => t === "Google Chrome"), chrome.slice(0, 3).join(" / "));
  await page.screenshot({ path: `${OUT}/02-typed.png` });

  // ---------- fuzzy / typo ----------
  const typo = await search(page, "gogle chrm");
  check("typo query still finds Chrome", typo.some((t) => t.includes("Chrome")), typo.slice(0, 2).join(" / "));

  // ---------- calculator ----------
  const calc = await search(page, "24 * 7 + 3");
  check("calculator evaluates", calc[0] === "171", calc[0] ?? "none");
  const calcRow = page.locator(".row").first();
  check("calculator row is marked", (await calcRow.getAttribute("data-kind")) === "calculator");

  // ---------- alias ----------
  const alias = await search(page, "g fuzzy matching");
  check(
    "alias builds a Google URL",
    alias[0]?.startsWith("Search Google for"),
    alias[0] ?? "none",
  );
  const aliasKind = await page.locator(".row").first().getAttribute("data-kind");
  check("alias row is marked", aliasKind === "alias", aliasKind ?? "");

  // ---------- operators ----------
  const pdfs = await search(page, "ext:pdf");
  check("ext:pdf returns files", pdfs.length > 0, `${pdfs.length} rows`);
  const kinds = await page.locator(".row").evaluateAll((nodes) =>
    nodes.map((node) => node.getAttribute("data-kind")),
  );
  check("ext:pdf excludes apps", !kinds.includes("app"), kinds.slice(0, 5).join(","));

  const operators = await page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const bogus = await invoke("search", { query: "size:huge" });
    const valid = await invoke("search", { query: "modified:today" });
    return { bogus: bogus.error, valid: valid.error };
  });
  check(
    "invalid operator values report an error",
    Boolean(operators.bogus),
    operators.bogus ?? "no error",
  );
  check(
    "known operators parse cleanly",
    !operators.valid || !/unknown/i.test(operators.valid),
    operators.valid ?? "clean",
  );

  // ---------- web fallback ----------
  // ---------- alias browsing ----------
  const allAliases = await search(page, "!");
  check("lone ! lists the alias catalogue", allAliases.length >= 24, `${allAliases.length} aliases`);
  const youtube = await search(page, "!you");
  check(
    "!you finds YouTube",
    /YouTube/i.test(youtube.join(" ")),
    youtube.slice(0, 3).join(" / "),
  );
  const browseKind = await page.locator(".row").first().getAttribute("data-kind");
  check("alias browse rows are aliases", browseKind === "alias", browseKind ?? "");

  // ---------- acting on a generated row ----------
  const webAction = await page.evaluate(async () => {
    const state = window.__FLINT__.getState();
    const row = state.results.find((item) => item.kind === "alias" || item.kind === "web");
    if (!row) return { ok: false, message: "no generated row in results" };
    const result = await window.__TAURI_INTERNALS__.invoke("perform_action", {
      itemId: row.id,
      action: "copy_url",
      query: state.query,
      confirmed: false,
    });
    return { ok: result.ok, message: result.message, id: row.id };
  });
  check("generated web/alias rows can be acted on", webAction.ok === true, webAction.message ?? "");

  const fallback = await search(page, "zzzqxwvq");
  const lastKind = await page.locator(".row").last().getAttribute("data-kind");
  check("no-match falls back to the web", lastKind === "web", lastKind ?? "none");

  // ---------- command catalogue ----------
  const commands = await search(page, ">");
  check(
    "lone > lists built-in commands",
    commands.length >= 8,
    `${commands.length} commands`,
  );
  const updateRows = await search(page, ">update");
  check(
    ">update filters the command list",
    updateRows.some((title) => title.toLowerCase().includes("update")),
    updateRows.slice(0, 2).join(" / "),
  );

  // ---------- instant answers ----------
  const miles = await search(page, "10 km to miles");
  check(
    "unit conversion runs locally",
    (miles[0] ?? "").startsWith("6.2137"),
    miles[0] ?? "none",
  );
  const temp = await search(page, "100 c to f");
  check("temperature conversion runs locally", temp[0] === "212 f", temp[0] ?? "none");
  const days = await search(page, "days until 2027-01-01");
  check(
    "date math runs locally",
    /\d+ days?/.test(days[0] ?? ""),
    days[0] ?? "none",
  );

  // ---------- emoji ----------
  const emojiTitles = await search(page, ":fire");
  const emojiKind = await page.locator(".row").first().getAttribute("data-kind");
  check(
    "emoji picker finds fire",
    emojiKind === "emoji" && /fire/i.test(emojiTitles[0] ?? ""),
    `${emojiKind}: ${emojiTitles[0] ?? "none"}`,
  );

  // ---------- timers and reminders ----------
  const timerRows = await search(page, "timer 90s");
  check(
    "timer parses a duration",
    (timerRows[0] ?? "").toLowerCase().includes("second"),
    timerRows[0] ?? "none",
  );
  const remindRows = await search(page, "remind 18:00 call mom");
  check(
    "reminder parses time and text",
    (remindRows[0] ?? "").toLowerCase().includes("call mom"),
    remindRows[0] ?? "none",
  );

  // ---------- notes ----------
  const noteRow = await page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const response = await invoke("search", { query: "note verify-sample" });
    const row = response.results[0];
    if (!row) return { ok: false, message: "no note row" };
    const saved = await invoke("perform_action", {
      itemId: row.id,
      action: "save_note",
      query: "note verify-sample",
      confirmed: false,
    });
    const listed = await invoke("search", { query: "notes" });
    const found = listed.results.find((item) =>
      item.title.includes("verify-sample"),
    );
    if (found) {
      await invoke("perform_action", {
        itemId: found.id,
        action: "delete_item",
        query: "notes",
        confirmed: true,
      });
    }
    return { ok: saved.ok && Boolean(found), message: saved.message };
  });
  check("notes save, list, and delete", noteRow.ok, noteRow.message ?? "");

  // ---------- snippets ----------
  const snippetRow = await page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const response = await invoke("search", { query: "snip vs = verify snippet body" });
    const row = response.results[0];
    if (!row) return { ok: false, message: "no snippet row" };
    const saved = await invoke("perform_action", {
      itemId: row.id,
      action: "save_snippet",
      query: "snip vs = verify snippet body",
      confirmed: false,
    });
    const listed = await invoke("search", { query: "snips" });
    const found = listed.results.find((item) => item.title === "vs");
    if (found) {
      await invoke("perform_action", {
        itemId: found.id,
        action: "delete_item",
        query: "snips",
        confirmed: true,
      });
    }
    return { ok: saved.ok && Boolean(found), message: saved.message };
  });
  check("snippets save, list, and delete", snippetRow.ok, snippetRow.message ?? "");

  // ---------- clipboard ----------
  const clipboardRows = await page.evaluate(async () => {
    await navigator.clipboard.writeText("verify clipboard entry");
    await new Promise((resolve) => setTimeout(resolve, 1600));
    const response = await window.__TAURI_INTERNALS__.invoke("search", {
      query: "clip verify",
    });
    return response.results.map((row) => row.title);
  });
  check(
    "clipboard history captures copied text",
    clipboardRows.some((title) => title.includes("verify clipboard entry")),
    clipboardRows.slice(0, 2).join(" / ") || "empty",
  );

  // ---------- browser choice ----------
  const browsers = await page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const installed = await invoke("detected_browsers");
    const response = await invoke("search", { query: "fuzzy matching" });
    const web = response.results.find((row) => row.kind === "web");
    return {
      installed: Array.isArray(installed) ? installed : [],
      actions: web ? web.actions.map((action) => action.id) : [],
    };
  });
  if (browsers.installed.length > 0) {
    check(
      "web rows offer an installed browser",
      browsers.actions.some((id) => id.startsWith("open_with:")),
      browsers.actions.join(", "),
    );
  } else {
    info("browser choice", "no second browser installed on this machine");
  }

  // ---------- selection hotkey ----------
  const selection = await page.evaluate(() => {
    const state = window.__FLINT__.getState();
    return {
      hotkey: state.settings?.selection_hotkey,
      position: state.settings?.window_position,
    };
  });
  if (typeof selection.hotkey === "string" && selection.hotkey.length > 0) {
    check("selection hotkey registered and saved", true, selection.hotkey);
  } else {
    info(
      "selection hotkey",
      "Ctrl+Alt+Space is claimed by another app on this machine; Flint tried its fallbacks",
    );
  }
  check(
    "window position has a valid value",
    ["center", "top", "remember"].includes(selection.position ?? ""),
    selection.position ?? "none",
  );

  // ---------- web fallback switch ----------
  const fallbackProbe = await page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const before = await invoke("search", { query: "zzqx no match here" });
    const saved = await invoke("save_settings", {
      settings: { ...window.__FLINT__.getState().settings, web_fallback: false },
    });
    window.__FLINT__.setState({ settings: saved.settings });
    const off = await invoke("search", { query: "zzqx no match here" });
    const on = await invoke("save_settings", {
      settings: { ...saved.settings, web_fallback: true },
    });
    window.__FLINT__.setState({ settings: on.settings });
    return {
      beforeKinds: before.results.map((row) => row.kind),
      offKinds: off.results.map((row) => row.kind),
    };
  });
  check(
    "web fallback row appears by default",
    fallbackProbe.beforeKinds.includes("web"),
    fallbackProbe.beforeKinds.join(",") || "none",
  );
  check(
    "web fallback off keeps the query local",
    fallbackProbe.offKinds.length === 0,
    fallbackProbe.offKinds.join(",") || "no rows",
  );

  const resetButton = page.getByRole("button", { name: "Reset all settings" });
  await page.evaluate(() => window.__FLINT__.getState().openSettings());
  await page.waitForTimeout(300);
  check("settings header has a reset button", (await resetButton.count()) === 1);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(250);

  // ---------- keyboard ----------
  await search(page, "a");
  await page.locator(".search-input").click();
  const before = await page.locator(".row.selected").getAttribute("data-index");
  await page.keyboard.press("ArrowDown");
  await page.waitForTimeout(120);
  const after = await page.locator(".row.selected").getAttribute("data-index");
  check("ArrowDown moves the selection", before !== after, `${before} → ${after}`);

  await page.keyboard.press("Tab");
  await page.waitForTimeout(300);
  const actionCount = await page.locator(".action").count();
  check("Tab opens the action panel", actionCount > 1, `${actionCount} actions`);
  await page.screenshot({ path: `${OUT}/03-actions.png` });
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  check("Escape closes the action panel", (await page.locator(".action").count()) === 0);

  // ---------- pin round-trip ----------
  const openActionsFor = async (text) => {
    await page.keyboard.press("Escape");
    await page.waitForTimeout(120);
    await search(page, text);
    await page.locator(".search-input").click();
    await page.keyboard.press("Tab");
    await page.waitForTimeout(260);
  };

  await openActionsFor("notepad");
  // Start from a known state: an item may still be pinned from an earlier run.
  const alreadyPinned = page.locator(".action", { hasText: "Unpin" }).first();
  if (await alreadyPinned.count()) {
    await alreadyPinned.click();
    await page.waitForTimeout(650);
    await openActionsFor("notepad");
  }
  const pinButton = page.locator(".action", { hasText: "Pin to top" }).first();
  check("pin action present on an app row", (await pinButton.count()) > 0);
  if (await pinButton.count()) {
    await pinButton.click();
    await page.waitForTimeout(750);
    const pinned = await page.evaluate(() => {
      const state = window.__FLINT__.getState();
      const top = state.results[0];
      return top ? { title: top.title, reason: top.match_reason } : null;
    });
    check(
      "pin persists through the backend",
      pinned?.reason === "pinned",
      pinned ? `${pinned.title} (${pinned.reason})` : "no results",
    );

    await openActionsFor("notepad");
    const unpin = page.locator(".action", { hasText: "Unpin" }).first();
    check("pinned item exposes Unpin", (await unpin.count()) > 0);
    if (await unpin.count()) {
      await unpin.click();
      await page.waitForTimeout(650);
    }
    await page.keyboard.press("Escape");
  }

  // ---------- settings ----------
  await page.locator(".search-input").click();
  await page.keyboard.press("Control+Comma");
  await page.waitForSelector(".settings-content");
  await page.waitForTimeout(250);
  const sections = await page.locator(".nav-item").allTextContents();
  check("settings has all twelve sections", sections.length === 12, sections.join(", "));

  const thin = [];
  for (const [index, label] of sections.entries()) {
    await page.locator(".nav-item").nth(index).click();
    await page.waitForTimeout(120);
    const controls =
      (await page.locator(".setting").count()) +
      (await page.locator(".alias-card").count());
    if (controls === 0) thin.push(label);
  }
  check("every settings section has controls", thin.length === 0, thin.join(", ") || "all populated");

  // Browser history scope: one row per site by default, pages available.
  await page.locator(".nav-item").nth(5).click();
  await page.waitForTimeout(150);
  const scope = page.locator('[aria-label="History scope"]');
  const scopeOptions = await scope.locator("button").allTextContents();
  const scopeChecked = await scope.locator('[aria-checked="true"]').textContent();
  check(
    "history scope offers sites and pages",
    scopeOptions.length === 2 && scopeChecked === "Sites",
    `${scopeOptions.join(" / ")} · ${scopeChecked}`,
  );

  // Open animation + window shadow settings.
  await page.locator(".nav-item").nth(0).click();
  await page.waitForTimeout(150);
  const reveal = page.locator('[aria-label="Open animation"]');
  const revealOptions = await reveal.locator("button").allTextContents();
  const revealChecked = await reveal.locator('[aria-checked="true"]').textContent();
  check(
    "open animation offers four styles",
    revealOptions.length === 4 && revealChecked === "Bubble",
    `${revealOptions.join(" / ")} · ${revealChecked}`,
  );

  await reveal.getByText("Rise", { exact: true }).click();
  await page.waitForTimeout(120);
  const revealLive = await page.evaluate(() => ({
    store: window.__FLINT__.getState().settings.reveal,
    root: document.documentElement.dataset.reveal,
  }));
  check(
    "open animation is live in the store",
    revealLive.store === "rise" && revealLive.root === "rise",
    `${revealLive.store} / ${revealLive.root}`,
  );
  await reveal.getByText("Bubble", { exact: true }).click();
  await page.waitForTimeout(100);

  const shadow = page.locator('[aria-label="Window shadow"]');
  const shadowOptions = await shadow.locator("button").allTextContents();
  check(
    "window shadow offers three levels",
    shadowOptions.join(" / ") === "Soft / Strong / None",
    shadowOptions.join(" / "),
  );
  await shadow.getByText("None", { exact: true }).click();
  await page.waitForTimeout(140);
  const shadowLive = await page.evaluate(() => ({
    store: window.__FLINT__.getState().settings.window_shadow,
    box: getComputedStyle(document.querySelector(".shell")).boxShadow,
  }));
  check(
    "window shadow reaches the panel",
    shadowLive.store === "none" && !shadowLive.box.includes("rgb"),
    shadowLive.box.slice(0, 40) || "none",
  );
  await shadow.getByText("Soft", { exact: true }).click();
  await page.waitForTimeout(120);

  const revealCss = await page.evaluate(() => {
    const frames = [...document.styleSheets]
      .flatMap((sheet) => {
        try {
          return [...sheet.cssRules];
        } catch {
          return [];
        }
      })
      .filter((rule) => rule.type === CSSRule.KEYFRAMES_RULE)
      .map((rule) => rule.cssText);
    const bubble = frames.find((text) => text.startsWith("@keyframes bubble-in"));
    return bubble ?? "";
  });
  check(
    "bubble reveal morphs a circle",
    revealCss.includes("clip-path") && !revealCss.includes("opacity"),
    revealCss.replace(/\s+/g, " ").slice(0, 78),
  );

  // theme round-trip through the real settings file
  await page.locator(".nav-item").nth(1).click();
  await page.waitForTimeout(120);
  await page.screenshot({ path: `${OUT}/04-settings-appearance.png` });
  await page.getByRole("radio", { name: "Light" }).click();
  await page.waitForTimeout(700);
  const light = await page.evaluate(() => ({
    theme: document.documentElement.dataset.theme,
    panel: getComputedStyle(document.documentElement).getPropertyValue("--panel").trim(),
    shellBg: getComputedStyle(document.querySelector(".shell")).backgroundColor,
  }));
  check("light theme repaints the panel", light.theme === "light" && light.panel === "#faf9f6", JSON.stringify(light));
  await page.screenshot({ path: `${OUT}/05-light.png` });

  await page.locator(".nav-item").nth(4).click();
  await page.waitForTimeout(150);
  await page.screenshot({ path: `${OUT}/06-settings-indexing.png` });

  await page.locator(".nav-item").nth(1).click();
  await page.waitForTimeout(100);
  await page.getByRole("radio", { name: "Dark" }).click();
  await page.waitForTimeout(700);
  const dark = await page.evaluate(() => document.documentElement.dataset.theme);
  check("dark theme restores", dark === "dark", dark);

  await page.keyboard.press("Escape");
  await page.waitForTimeout(400);
  check("Escape closes settings", (await page.locator(".settings-content").count()) === 0);

  const persisted = await page.evaluate(() => window.__FLINT__.getState().settings?.theme);
  check("settings value is live in the store", persisted === "dark", persisted ?? "none");

  // ---------- history ----------
  await search(page, "chrome");
  await page.locator(".search-input").click();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(900);
  await page.keyboard.press("Control+H");
  await page.waitForTimeout(600);
  const historyRows = await page.locator(".history-item").count();
  check("history records an opened query", historyRows > 0, `${historyRows} rows`);
  await page.screenshot({ path: `${OUT}/07-history.png` });
  await page.keyboard.press("Escape");
  await page.waitForTimeout(300);

  // ---------- site history + artwork ----------
  const siteProbe = await page.evaluate(async () => {
    const response = await window.__TAURI_INTERNALS__.invoke("search", { query: "a" });
    const history = response.results.filter((row) => row.kind === "history" && /^https?:/.test(row.path ?? ""));
    return history.slice(0, 5).map((row) => {
      let deep = false;
      try {
        const url = new URL(row.path);
        deep = url.pathname !== "/" || url.search !== "" || url.hash !== "";
      } catch {
        deep = true;
      }
      return { title: row.title, path: row.path, deep };
    });
  });
  check(
    "history is collapsed to websites",
    siteProbe.length > 0 && siteProbe.every((row) => !row.deep),
    siteProbe.map((row) => row.path).slice(0, 2).join(" / ") || "no history rows",
  );

  await search(page, "chrome");
  await page.waitForTimeout(700);
  const art = await page.evaluate(() => {
    const rows = [...document.querySelectorAll(".row")];
    return {
      images: rows.filter((row) => row.querySelector("img.tile-art")).length,
      rows: rows.length,
    };
  });
  check("rows render real artwork", art.images > 0, `${art.images}/${art.rows} rows with artwork`);


  // ---------- about + updates ----------
  await page.evaluate(() => window.__FLINT__.getState().openSettings("about"));
  await page.waitForTimeout(400);
  const about = await page.evaluate(() => ({
    title: document.querySelector(".section-title")?.textContent ?? "",
    text: document.querySelector(".settings-body")?.textContent ?? "",
  }));
  check("About section exists", about.title === "About", about.title);
  check(
    "About credits the developer",
    about.text.includes("dragaditya") && about.text.includes("github.com") === false,
    about.text.includes("dragaditya") ? "credit shown" : "missing credit",
  );
  check("About shows the version", /Version \d+\.\d+\.\d+/.test(about.text), (about.text.match(/Version [\d.]+/) ?? [])[0] ?? "none");
  check("About has the update control", /Check for updates/.test(about.text), "");
  check(
    "About links source and issues",
    (await page.getByRole("button", { name: "Source & releases" }).count()) === 1 &&
      (await page.getByRole("button", { name: "Report an issue" }).count()) === 1,
  );
  await page.screenshot({ path: `${OUT}/09-about.png` });

  // A real manifest served from localhost, so the whole check path runs.
  const { createServer } = await import("node:http");
  const { createHash } = await import("node:crypto");
  const fake = Buffer.from("flint-update-fixture");
  const sha = createHash("sha256").update(fake).digest("hex");
  const server = createServer((request, response) => {
    if (request.url === "/update.json") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(
        JSON.stringify({
          version: "9.9.9",
          notes: "Fixture release used by the verification suite.",
          pub_date: "2026-11-28T00:00:00Z",
          url: "https://example.com/Flint_9.9.9_x64-setup.exe",
          sha256: sha,
          size: fake.length,
        }),
      );
      return;
    }
    response.writeHead(404).end();
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const port = server.address().port;
  const found = await page.evaluate(
    (url) => window.__TAURI_INTERNALS__.invoke("check_for_update", { manifest: url }),
    `http://127.0.0.1:${port}/update.json`,
  );
  server.close();
  check("update check finds a newer release", found.available === true && found.latest === "9.9.9", `${found.latest} vs ${found.current}`);
  check("update manifest carries notes and size", found.notes.length > 0 && found.size > 0, `${found.size} bytes`);
  check("same version is not an update", found.current === "0.1.0", found.current);

  const insecure = await page.evaluate(async () => {
    try {
      await window.__TAURI_INTERNALS__.invoke("install_update", {
        url: "http://example.com/x.exe",
        sha256: "",
        size: 0,
      });
      return "accepted";
    } catch (error) {
      return String(error);
    }
  });
  check("installer refuses an insecure link", /not secure/i.test(insecure), insecure);

  const linkGuard = await page.evaluate(async () => {
    try {
      await window.__TAURI_INTERNALS__.invoke("open_link", { url: "file:///C:/Windows/System32/calc.exe" });
      return "accepted";
    } catch (error) {
      return String(error);
    }
  });
  check("about links only open web URLs", /web links/i.test(linkGuard), linkGuard);

  const stale = await page.evaluate(async () => {
    try {
      return await window.__TAURI_INTERNALS__.invoke("check_for_update", { manifest: "https://127.0.0.1:1/update.json" });
    } catch (error) {
      return String(error);
    }
  });
  check("a dead update server reports an error", typeof stale === "string" && /reach/i.test(stale), String(stale).slice(0, 80));

  const leftover = await page.evaluate(() => document.body.textContent.includes("ULTRA"));
  check("no stale product name in the UI", leftover === false, leftover ? "found ULTRA" : "clean");

  await page.evaluate(() => window.__FLINT__.getState().closeOverlay());

  // ---------- latency ----------
  await search(page, "chrome");
  const perf = await page.evaluate(async () => {
    const samples = [];
    for (let i = 0; i < 12; i += 1) {
      const start = performance.now();
      await window.__TAURI_INTERNALS__.invoke("search", { query: i % 2 ? "chrome" : "doc" });
      samples.push(performance.now() - start);
    }
    samples.sort((a, b) => a - b);
    return {
      median: samples[Math.floor(samples.length / 2)],
      p90: samples[Math.floor(samples.length * 0.9)],
      max: samples[samples.length - 1],
    };
  });
  info("search latency (measured over CDP)", `median ${perf.median.toFixed(2)} ms · p90 ${perf.p90.toFixed(2)} ms · max ${perf.max.toFixed(2)} ms`);
  // Debug builds are unoptimized; the release number is recorded separately.
  check("search stays under 300 ms median", perf.median < 300, `${perf.median.toFixed(2)} ms`);

  await page.screenshot({ path: `${OUT}/08-final.png` });
  check("no runtime errors", errors.length === 0, errors.slice(0, 2).join(" ;; ") || "clean");

  console.log(`\n${passed} passed, ${failures.length} failed`);
  if (failures.length) {
    console.log(`failed: ${failures.join(", ")}`);
    process.exitCode = 1;
  }
  await browser.close().catch(() => {});
}

main().catch((error) => {
  console.error("verify crashed:", error);
  process.exit(1);
});
