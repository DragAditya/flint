//! Self-updates over GitHub Releases.
//!
//! Flint never phones home on its own schedule: this module only runs when the
//! user asks, or once per launch when the About toggle is on. The manifest is a
//! plain HTTPS file next to the installer, and the installer is verified by
//! SHA-256 before it is allowed to run.

use std::io::Read;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// The public release channel. Change it here if the repository moves.
#[allow(dead_code)] // Documents the channel; the manifest URL is built from it.
const REPO: &str = "dragaditya/flint";
const MANIFEST: &str = "https://github.com/dragaditya/flint/releases/latest/download/update.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pub_date: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheck {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub notes: String,
    pub pub_date: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub received: u64,
    pub total: u64,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent(concat!("Flint/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn digits(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .take_while(|part| part.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

/// True when `candidate` is a newer release than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let a = digits(candidate);
    let b = digits(current);
    for index in 0..a.len().max(b.len()) {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

pub fn check(manifest_override: Option<&str>) -> Result<UpdateCheck, String> {
    let url = manifest_override
        .map(str::to_string)
        .or_else(|| std::env::var("FLINT_UPDATE_MANIFEST").ok())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| MANIFEST.to_string());

    let response = agent().get(&url).header("Accept", "application/json").call();
    let mut response = match response {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => {
            return Err("No release has been published yet.".into());
        }
        Err(error) => return Err(format!("Couldn't reach the update server: {error}")),
    };

    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("Couldn't read the update manifest: {error}"))?;
    let manifest: UpdateManifest = serde_json::from_str(&body)
        .map_err(|_| "The update server sent a manifest this build can't read.".to_string())?;

    let current = env!("CARGO_PKG_VERSION").to_string();
    let available = is_newer(&manifest.version, &current);
    Ok(UpdateCheck {
        available,
        current,
        latest: manifest.version,
        notes: manifest.notes,
        pub_date: manifest.pub_date,
        url: manifest.url,
        sha256: manifest.sha256,
        size: manifest.size,
    })
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Downloads, verifies, and launches the installer. Flint quits so the NSIS
/// package can replace its files; the installer's finish page starts it again.
pub fn install(app: &AppHandle, url: &str, sha256: &str, size: u64) -> Result<(), String> {
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|error| format!("Couldn't download the update: {error}"))?;

    let total = response.body().content_length().unwrap_or(size);
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(128 * 1024 * 1024)
        .reader();

    let mut bytes: Vec<u8> = Vec::with_capacity(total.min(64 * 1024 * 1024) as usize);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("The update download stopped: {error}"))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        // A failed emit must never abort an otherwise good download.
        let _ = app.emit(
            "update-progress",
            UpdateProgress {
                received: bytes.len() as u64,
                total,
            },
        );
    }

    let actual = hex(&sha256_digest(&bytes));
    if !actual.eq_ignore_ascii_case(sha256.trim()) {
        return Err("The update file failed its integrity check and was discarded.".into());
    }

    let stamp = &actual[..12];
    let path = std::env::temp_dir().join(format!("flint-update-{stamp}.exe"));
    std::fs::write(&path, &bytes).map_err(|error| format!("Couldn't save the installer: {error}"))?;

    let _ = app.emit("update-installing", ());
    std::process::Command::new(&path)
        .arg("/S")
        .spawn()
        .map_err(|error| format!("Couldn't start the installer: {error}"))?;

    // The silent installer closes the running app itself; this is the belt to
    // that braces, so the files are never locked when it starts copying.
    std::thread::sleep(Duration::from_millis(900));
    app.exit(0);
    Ok(())
}

// ---------------------------------------------------------------- sha-256

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (index, word) in w.iter_mut().take(16).enumerate() {
        let at = index * 4;
        *word = u32::from_be_bytes([block[at], block[at + 1], block[at + 2], block[at + 3]]);
    }
    for index in 16..64 {
        let s0 = w[index - 15].rotate_right(7)
            ^ w[index - 15].rotate_right(18)
            ^ (w[index - 15] >> 3);
        let s1 = w[index - 2].rotate_right(17)
            ^ w[index - 2].rotate_right(19)
            ^ (w[index - 2] >> 10);
        w[index] = w[index - 16]
            .wrapping_add(s0)
            .wrapping_add(w[index - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for index in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[index])
            .wrapping_add(w[index]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *slot = slot.wrapping_add(value);
    }
}

pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut chunks = data.chunks_exact(64);
    let mut block = [0u8; 64];
    for chunk in &mut chunks {
        block.copy_from_slice(chunk);
        compress(&mut state, &block);
    }

    let rest = chunks.remainder();
    let mut tail = [0u8; 128];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let end = if rest.len() < 56 { 64 } else { 128 };
    tail[end - 8..end].copy_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in tail[..end].chunks_exact(64) {
        block.copy_from_slice(chunk);
        compress(&mut state, &block);
    }

    let mut out = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[allow(dead_code)]
pub fn sha256_hex(data: &[u8]) -> String {
    hex(&sha256_digest(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_published_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"The quick brown fox jumps over the lazy dog"),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn version_compare_handles_padding_and_prefix() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("1.2", "1.1.9"));
        assert!(!is_newer("1.0.0", "1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn manifest_round_trips() {
        let raw = r#"{
            "version": "0.2.0",
            "notes": "Faster search.",
            "pub_date": "2026-11-28T10:00:00Z",
            "url": "https://example.com/Flint_0.2.0_x64-setup.exe",
            "sha256": "abc",
            "size": 1234
        }"#;
        let manifest: UpdateManifest = serde_json::from_str(raw).expect("manifest");
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.size, 1234);
    }

    #[test]
    fn repo_constant_is_wired() {
        assert_eq!(REPO, "dragaditya/flint");
        assert!(MANIFEST.contains(REPO));
    }
}
