//! Read-only clipboard watcher.
//!
//! Windows exposes no reliable event for "the clipboard changed" that does not
//! also require a window handle, so this polls the sequence number, which is a
//! single cheap call. Anything a password manager marks as secret is skipped
//! before the text is ever stored.

use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{AppHandle, Manager};

use crate::state::AppState;

static LAST_SEQUENCE: AtomicU32 = AtomicU32::new(0);

#[cfg(windows)]
fn sequence_number() -> u32 {
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
    unsafe { GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
fn sequence_number() -> u32 {
    0
}

#[cfg(windows)]
fn format_registered(name: &str) -> u32 {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;

    let wide: Vec<u16> = std::ffi::OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
}

#[cfg(windows)]
fn has_format(name: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable;
    let format = format_registered(name);
    format != 0 && unsafe { IsClipboardFormatAvailable(format) } != 0
}

#[cfg(not(windows))]
fn has_format(_name: &str) -> bool {
    false
}

/// Reads CF_UNICODETEXT from the clipboard. Returns `None` when the clipboard
/// is empty, holds no text, or is locked by another process right now.
#[cfg(windows)]
pub fn read_text() -> Option<String> {
    use windows_sys::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    let opened = unsafe { OpenClipboard(std::ptr::null_mut()) } != 0;
    if !opened {
        return None;
    }

    let handle: HANDLE = unsafe { GetClipboardData(CF_UNICODETEXT) };
    if handle.is_null() {
        unsafe { CloseClipboard() };
        return None;
    }

    let locked = unsafe { GlobalLock(handle as HGLOBAL) } as *const u16;
    if locked.is_null() {
        unsafe { CloseClipboard() };
        return None;
    }

    let size = unsafe { GlobalSize(handle as HGLOBAL) };
    let mut len = 0usize;
    let max = size / 2;
    while len < max {
        if unsafe { *locked.add(len) } == 0 {
            break;
        }
        len += 1;
    }
    let slice = unsafe { std::slice::from_raw_parts(locked, len) };
    let text = String::from_utf16_lossy(slice);

    unsafe {
        GlobalUnlock(handle as HGLOBAL);
        CloseClipboard();
    }

    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(not(windows))]
pub fn read_text() -> Option<String> {
    None
}

/// Replaces the clipboard contents with plain text.
#[cfg(windows)]
pub fn write_text(text: &str) -> bool {
    use windows_sys::Win32::Foundation::HGLOBAL;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    const CF_UNICODETEXT: u32 = 13;

    let opened = unsafe { OpenClipboard(std::ptr::null_mut()) } != 0;
    if !opened {
        return false;
    }

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    let handle: HGLOBAL = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) };
    if handle.is_null() {
        unsafe { CloseClipboard() };
        return false;
    }
    let locked = unsafe { GlobalLock(handle) } as *mut u16;
    if locked.is_null() {
        unsafe { CloseClipboard() };
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), locked, wide.len());
        GlobalUnlock(handle);
        EmptyClipboard();
        SetClipboardData(CF_UNICODETEXT, handle);
        CloseClipboard();
    }
    true
}

#[cfg(not(windows))]
pub fn write_text(_text: &str) -> bool {
    false
}

/// Reads the current selection from the foreground window.
///
/// Windows has no reliable "read selection" API that works across every app,
/// so this uses the universal fallback: copy, read, restore. The user's
/// clipboard is put back afterwards.
pub fn capture_selection() -> Option<String> {
    let before = sequence_number();
    let previous = read_text();
    crate::input::send_copy();
    for _ in 0..14 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        if sequence_number() != before {
            break;
        }
    }
    let captured = read_text();
    if let Some(previous) = previous {
        if captured.as_deref() != Some(previous.as_str()) {
            write_text(&previous);
        }
    }
    captured.filter(|text| !text.trim().is_empty())
}

/// Password managers set this format on copied secrets so clipboard tools skip
/// them. Respecting it is the difference between a useful tool and a leak.
fn is_private() -> bool {
    has_format("ExcludeClipboardContentFromMonitorProcessing")
}

/// Polls forever. Cheap when nothing changed: one syscall per tick.
pub fn spawn_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        LAST_SEQUENCE.store(sequence_number(), Ordering::Relaxed);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));

            let state = app.state::<AppState>();
            let settings = state.settings.read().unwrap().clone();
            if !settings.clipboard_history {
                LAST_SEQUENCE.store(sequence_number(), Ordering::Relaxed);
                continue;
            }

            let current = sequence_number();
            if current == LAST_SEQUENCE.load(Ordering::Relaxed) {
                continue;
            }
            LAST_SEQUENCE.store(current, Ordering::Relaxed);

            if is_private() {
                continue;
            }
            let Some(text) = read_text() else {
                continue;
            };
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.len() > 30_000 {
                continue;
            }

            let stored = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.push_clipboard(trimmed, settings.clipboard_max_entries).ok())
                .unwrap_or(false);
            if !stored {
                continue;
            }
            if let Ok(mut items) = state.clipboard.write() {
                items.retain(|row| row.text != trimmed);
                items.insert(
                    0,
                    crate::database::ClipRow {
                        id: 0,
                        text: trimmed.to_string(),
                        created_at: chrono::Utc::now().timestamp(),
                    },
                );
                items.truncate(settings.clipboard_max_entries);
            }
        }
    });
}
