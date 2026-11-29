# Flint

A keyboard-first launcher for Windows 10/11, built with Tauri 2, Rust, React, and SQLite.
Everything is local by default: no accounts, no telemetry. The only background
request is one release check, and it can be switched off.

Press `Alt+Space` (or whatever you bind) and type.

## What it does

- **Apps, files, folders** — indexed from the folders you choose, plus Start Menu and
  Windows Apps, with typo tolerance (`gogle chrm` finds Google Chrome).
- **Browser history and bookmarks** — Chrome, Brave, Edge, Vivaldi, Opera, Firefox.
- **Web first** — a query with no local match still gives you a web row, using the
  engine you pick. Turn it off in Settings → Search → Web fallback and no query
  ever leaves the PC.
- **Open in a specific browser** — every URL row offers Open in Chrome/Brave/Edge/…
  when more than one is installed (`Tab` to see the actions).
- **Instant answers**, computed locally: `24 * 7`, `10 km to miles`, `100 c to f`,
  `days until 2027-01-01`.
- **Online answers**, off by default: weather (`weather berlin`), currency
  (`100 usd to eur`), IP (`my ip`), translate (`translate hello to german`), and
  Google search suggestions. One master switch.
- **Clipboard history** — `clip`, `clip invoice`. Enter pastes into the window you
  came from. Text only; password-manager copies are skipped.
- **Timers and reminders** — `timer 10m`, `timer 1h30m`, `remind 18:00 call mom`,
  `remind 2026-12-01 09:00 renew passport`.
- **Notes** — `note buy milk` saves it; `notes` lists them.
- **Snippets** — `snip addr = 12 Example Street` saves; `snip addr` pastes.
- **Emoji picker** — `:fire`, `:rocket`, `emoji check`.
- **File actions** — on any file row: reveal, properties, copy path, compress to ZIP,
  move to Downloads/Documents, convert image to PNG, move to Recycle Bin.
- **Search the selected text** — select text anywhere, press `Ctrl+Alt+Space`
  (falls back to `Ctrl+Shift+Space` if that combination is taken).
- **Command mode** — `>` lists built-in commands (`>update`, `>settings`, `>rebuild`).
- **Aliases** — `!` lists them, `!you lofi` searches YouTube, `g`, `!g`, `site:` work.
- **Operators** — `ext:pdf`, `type:file`, `folder:downloads`, `modified:today`,
  `size:>10mb`, `in:app`.
- **Window position** — Center, Top (Spotlight-style), or Remember where you left it.
- **Open animation** — Bubble (a circle opening from the middle), Rise, Fade, or None,
  with a speed control and a Soft / Strong / None shadow that stays inside the frame.
- **Browser history scope** — Sites (one row per website, so a watched video counts as
  a YouTube visit) or Pages (every visited URL), plus bookmarks and real site icons
  read from the local browser profile.
- **About and updates** — Settings → About shows the version, the author, and the
  release channel. Flint compares itself to the newest GitHub release, shows the
  notes, downloads the installer, checks its SHA-256, runs it, and comes back up.
- **Private mode**, history retention, pinning, adaptive ranking.
- **Reset** — the reset button at the top right of Settings restores every default
  in one confirmed click.

## Shortcuts

| Key | Action |
| --- | --- |
| `Alt+Space` | Show/hide the launcher |
| `Ctrl+Alt+Space` | Search the selected text |
| `↑` `↓` | Move selection |
| `Enter` | Open / copy / paste, depending on the row (the footer says which) |
| `Tab` | Open the action panel for the selected row |
| `Ctrl+Enter` | Reveal the file in Explorer |
| `Alt+Enter` | Properties |
| `Ctrl+C` | Copy the row's path, URL, or value |
| `Esc` | Close settings, actions, or the window |
| `Ctrl+,` | Settings |
| `Ctrl+H` | History |

## Privacy

- Settings and the SQLite database live in `%LOCALAPPDATA%\dev.dragaditya.flint\`.
- No network requests except: the page you explicitly open, the release check in
  About (one HTTPS GET, off-switch included), and — only with **Online answers**
  enabled — Open-Meteo (weather), Frankfurter (currency), ipify (IP), and Google
  (suggestions/translate).
- Clipboard monitoring skips entries marked by password managers.

## Build

```cmd
npm install
npm run build
cd src-tauri
cargo build --release
```

Or use the helper scripts:

- `scripts\build-debug.cmd` — debug build
- `scripts\build.cmd` — release build and installer
- `scripts\release.cmd 0.2.0 "notes"` — bump, build, hash, and publish to GitHub Releases
- `scripts\run-cdp.cmd` — run with a CDP port for automated verification
- `scripts\verify.mjs` — live UI/backend assertions over CDP

## Releasing an update

`scripts\release.cmd 0.2.0 "What changed"` writes the version into
`package.json`, `Cargo.toml`, and `tauri.conf.json`, builds the NSIS installer,
writes `update.json` (version, notes, size, SHA-256), and publishes both files to
`github.com/dragaditya/flint` with `gh release create --latest`. Installed copies
read `releases/latest/download/update.json`, so the next launch offers the update.

The first release needs the repository to exist:

```cmd
git init && git add . && git commit -m "Flint 0.1.0"
gh repo create dragaditya/flint --public --source . --push
scripts\release.cmd 0.1.0 "First release"
```

## Verified

`node scripts\verify.mjs` (via `scripts\run-cdp.cmd`) covers rendering, ranking,
operators, aliases, command mode, instant answers, emoji, timers, notes, snippets,
clipboard capture, browser choice, the web-fallback switch, the settings reset
button, theming, history, the About panel, the release manifest, the SHA-256 guard,
and search latency. Last run: **72 passed, 0 failed** on both builds.

Measured on the release build over the same harness: **median 21.3 ms, p90 24.2 ms,
max 29.3 ms** per keystroke search across the full index (debug builds run 66–130 ms).

## Installer

`src-tauri\target\release\bundle\nsis\Flint_0.1.0_x64-setup.exe` (3.84 MiB).
Built by `scripts\build.cmd`; `scripts\run-cdp-release.cmd` starts the release
binary with the CDP port for verification.
