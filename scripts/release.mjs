#!/usr/bin/env node
/**
 * Publishes a Flint release.
 *
 *   scripts\release.cmd 0.2.0 "What changed"
 *
 * Bumps every version field, builds the NSIS installer, writes update.json
 * (version, notes, size, SHA-256), and creates the GitHub release that installed
 * copies poll. Nothing is uploaded unless the build and the hash both succeed.
 */

import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

const REPO = "dragaditya/flint";
const root = process.cwd();
const version = (process.argv[2] ?? "").trim().replace(/^v/, "");
const notes = process.argv.slice(3).join(" ").trim();

if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error("Usage: scripts\\release.cmd <major.minor.patch> \"release notes\"");
  process.exit(1);
}

const packagePath = join(root, "package.json");
const lockPath = join(root, "package-lock.json");
const cargoPath = join(root, "src-tauri", "Cargo.toml");
const confPath = join(root, "src-tauri", "tauri.conf.json");

const pkg = JSON.parse(readFileSync(packagePath, "utf8"));
pkg.version = version;
writeFileSync(packagePath, `${JSON.stringify(pkg, null, 2)}\n`);

if (existsSync(lockPath)) {
  const lock = JSON.parse(readFileSync(lockPath, "utf8"));
  lock.version = version;
  if (lock.packages?.[""]) lock.packages[""].version = version;
  writeFileSync(lockPath, `${JSON.stringify(lock, null, 2)}\n`);
}

let cargo = readFileSync(cargoPath, "utf8");
cargo = cargo.replace(/^version = "[^"]*"/m, `version = "${version}"`);
writeFileSync(cargoPath, cargo);

const conf = JSON.parse(readFileSync(confPath, "utf8"));
conf.version = version;
writeFileSync(confPath, `${JSON.stringify(conf, null, 2)}\n`);

console.log(`\n▸ Version ${version} written to package.json, Cargo.toml, and tauri.conf.json`);

// The release must exist before the app can download anything from it.
const repoCheck = spawnSync("gh", ["repo", "view", REPO, "--json", "name"], {
  encoding: "utf8",
});
if (repoCheck.status !== 0) {
  console.error(
    `\nThe repository github.com/${REPO} does not exist yet.\n` +
      `Create it and push this project once, then run this command again:\n\n` +
      `  git init && git add . && git commit -m "Flint ${version}"\n` +
      `  gh repo create ${REPO} --public --source . --push\n`,
  );
  process.exit(1);
}

console.log("▸ Building the installer (this takes a few minutes)…");
const build = spawnSync("npm", ["run", "tauri", "build"], {
  stdio: "inherit",
  shell: true,
  env: process.env,
});
if (build.status !== 0) {
  console.error("\nBuild failed. Nothing was published.");
  process.exit(build.status ?? 1);
}

const installer = join(
  root,
  "src-tauri",
  "target",
  "release",
  "bundle",
  "nsis",
  `Flint_${version}_x64-setup.exe`,
);
if (!existsSync(installer)) {
  console.error(`\nExpected installer not found: ${installer}`);
  process.exit(1);
}

const bytes = readFileSync(installer);
const sha256 = createHash("sha256").update(bytes).digest("hex");
const size = statSync(installer).size;
const asset = basename(installer);
const url = `https://github.com/${REPO}/releases/download/v${version}/${encodeURIComponent(asset)}`;

const manifest = {
  version,
  notes: notes || `Flint ${version}`,
  pub_date: new Date().toISOString(),
  url,
  sha256,
  size,
};
const manifestPath = join(root, "src-tauri", "target", "release", "bundle", "nsis", "update.json");
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);

console.log(`▸ ${asset}`);
console.log(`  ${size.toLocaleString()} bytes · sha256 ${sha256}`);

const release = spawnSync(
  "gh",
  [
    "release",
    "create",
    `v${version}`,
    installer,
    manifestPath,
    "--repo",
    REPO,
    "--title",
    `Flint ${version}`,
    "--notes",
    manifest.notes,
    "--latest",
  ],
  { stdio: "inherit" },
);
if (release.status !== 0) {
  console.error("\nThe build is fine, but the release could not be published.");
  process.exit(release.status ?? 1);
}

console.log(`\n✓ Published ${url}`);
console.log(`✓ Installed copies check: https://github.com/${REPO}/releases/latest/download/update.json\n`);
