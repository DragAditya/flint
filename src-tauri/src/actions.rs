use tauri::{AppHandle, Emitter};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::indexer::IndexItem;
use crate::models::{ActionResult, ResultKind};
use crate::state::AppState;

fn ok(message: impl Into<String>, close_window: bool) -> ActionResult {
    ActionResult {
        ok: true,
        message: message.into(),
        close_window,
        refresh: false,
    }
}

fn fail(message: impl Into<String>) -> ActionResult {
    ActionResult {
        ok: false,
        message: message.into(),
        close_window: false,
        refresh: false,
    }
}

#[cfg(windows)]
fn shell_execute(verb: &str, file: &str, args: Option<&str>) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let verb_w = wide(verb);
    let file_w = wide(file);
    let args_w = args.map(wide).unwrap_or_default();
    let args_ptr = if args_w.is_empty() {
        std::ptr::null()
    } else {
        args_w.as_ptr()
    };

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            args_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL as i32,
        )
    };

    if (result as isize) <= 32 {
        Err(format!(
            "Windows could not open “{file}” (ShellExecute code {}).",
            result as isize
        ))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn shell_execute(_verb: &str, file: &str, _args: Option<&str>) -> Result<(), String> {
    Err(format!("Opening {file} is only supported on Windows."))
}

fn open_target(target: &str) -> Result<(), String> {
    if let Some(power) = target.strip_prefix("power:") {
        return power_action(power);
    }
    shell_execute("open", target, None)
}

#[cfg(windows)]
fn power_action(action: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    match action {
        "lock" => shell_execute("open", "rundll32.exe", Some("user32.dll,LockWorkStation")),
        "sleep" => shell_execute(
            "open",
            "rundll32.exe",
            Some("powrprof.dll,SetSuspendState 0,1,0"),
        ),
        "shutdown" | "restart" | "signout" => {
            let mut command = std::process::Command::new("shutdown");
            match action {
                "shutdown" => {
                    command.args(["/s", "/t", "0"]);
                }
                "restart" => {
                    command.args(["/r", "/t", "0"]);
                }
                _ => {
                    command.args(["/l"]);
                }
            }
            command.creation_flags(CREATE_NO_WINDOW);
            command
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not run power action: {e}"))
        }
        _ => Err("Unknown power action".into()),
    }
}

#[cfg(not(windows))]
fn power_action(_action: &str) -> Result<(), String> {
    Err("Power actions are only supported on Windows.".into())
}

fn copy(app: &AppHandle, text: &str) -> Result<(), String> {
    app.clipboard()
        .write_text(text)
        .map_err(|e| format!("Could not copy to clipboard: {e}"))
}

fn reveal(path: &str) -> Result<(), String> {
    if std::path::Path::new(path).is_dir() {
        return shell_execute("open", "explorer.exe", Some(&format!("\"{path}\"")));
    }
    shell_execute("open", "explorer.exe", Some(&format!("/select,\"{path}\"")))
}

fn terminal_here(path: &str) -> Result<(), String> {
    let escaped = path.replace('\'', "''");
    if shell_execute("open", "wt.exe", Some(&format!("-d \"{path}\""))).is_ok() {
        return Ok(());
    }
    shell_execute(
        "open",
        "powershell.exe",
        Some(&format!(
            "-NoExit -Command \"Set-Location -LiteralPath '{escaped}'\""
        )),
    )
}

fn update_usage(state: &AppState, item_id: &str, query: &str) {
    let settings = state.settings.read().unwrap().clone();
    if settings.private_mode || !settings.history_enabled {
        return;
    }
    if let Ok(db) = state.db.lock() {
        let _ = db.record_usage(item_id, query);
        let _ = db.record_query(query);
    }
    if let Ok(mut usage) = state.usage.write() {
        let entry = usage.entry(item_id.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used = chrono::Utc::now().timestamp();
    }
}


fn unique_path(path: std::path::PathBuf) -> std::path::PathBuf {
    if !path.exists() {
        return path;
    }
    let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{s}"))
        .unwrap_or_default();
    for index in 2..1000 {
        let candidate = parent.join(format!("{stem} {index}{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}

fn compress_to_zip(source: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if !source.is_file() {
        return Err("Only files can be compressed from here.".into());
    }
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("archive");
    let target = unique_path(
        source
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join(format!("{stem}.zip")),
    );
    let file = std::fs::File::create(&target).map_err(|e| format!("Could not create the ZIP: {e}"))?;
    let mut writer = zip::ZipWriter::new(file);
    let name = source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let options: zip::write::SimpleFileOptions =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer
        .start_file(name, options)
        .map_err(|e| format!("Could not add the file to the ZIP: {e}"))?;
    let mut input =
        std::fs::File::open(source).map_err(|e| format!("Could not read the file: {e}"))?;
    std::io::copy(&mut input, &mut writer).map_err(|e| format!("Could not write the ZIP: {e}"))?;
    writer
        .finish()
        .map_err(|e| format!("Could not finish the ZIP: {e}"))?;
    Ok(target)
}

fn convert_to_png(source: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let image = image::open(source).map_err(|e| format!("Could not read the image: {e}"))?;
    let target = unique_path(source.with_extension("png"));
    image
        .save(&target)
        .map_err(|e| format!("Could not write the PNG: {e}"))?;
    Ok(target)
}

fn move_into(source: &std::path::Path, folder: Option<std::path::PathBuf>) -> Result<std::path::PathBuf, String> {
    let folder = folder.ok_or_else(|| "That folder does not exist on this PC.".to_string())?;
    let name = source
        .file_name()
        .ok_or_else(|| "That item has no name.".to_string())?;
    let target = unique_path(folder.join(name));
    match std::fs::rename(source, &target) {
        Ok(()) => Ok(target),
        Err(_) => {
            // Cross-volume moves cannot rename; copy then remove.
            if source.is_dir() {
                return Err("Moving a folder to another drive is not supported.".into());
            }
            std::fs::copy(source, &target).map_err(|e| format!("Could not copy: {e}"))?;
            std::fs::remove_file(source).map_err(|e| format!("Copied, but could not remove the original: {e}"))?;
            Ok(target)
        }
    }
}

pub fn execute(
    app: &AppHandle,
    state: &AppState,
    item: &IndexItem,
    action: &str,
    query: &str,
) -> ActionResult {
    if item.kind == ResultKind::Calculator {
        let value = item.path.clone().unwrap_or_else(|| item.title.clone());
        return match copy(app, &value) {
            Ok(()) => ok(format!("Copied {value}"), true),
            Err(error) => fail(error),
        };
    }

    let target = item.path.clone().unwrap_or_default();

    if item.kind == ResultKind::File {
        let path = std::path::PathBuf::from(&target);
        match action {
            "zip" => {
                return match compress_to_zip(&path) {
                    Ok(target) => ok(format!("Created {}", target.display()), false),
                    Err(error) => fail(error),
                };
            }
            "convert_image" => {
                return match convert_to_png(&path) {
                    Ok(target) => ok(format!("Converted to {}", target.display()), false),
                    Err(error) => fail(error),
                };
            }
            "move_downloads" | "move_documents" => {
                let folder = if action == "move_downloads" {
                    dirs::download_dir()
                } else {
                    dirs::document_dir()
                };
                return match move_into(&path, folder) {
                    Ok(target) => ok(format!("Moved to {}", target.display()), true),
                    Err(error) => fail(error),
                };
            }
            _ => {}
        }
    }

    if item.kind == ResultKind::Answer {
        if action == "open_url" {
            let url = item.meta.clone().unwrap_or_default();
            return match open_target(&url) {
                Ok(()) => ok("Opened source", true),
                Err(error) => fail(error),
            };
        }
        return match copy(app, &target) {
            Ok(()) => ok(format!("Copied {target}"), true),
            Err(error) => fail(error),
        };
    }

    if item.kind == ResultKind::Emoji {
        // Copy without closing: picking several emoji in a row is normal.
        return match copy(app, &target) {
            Ok(()) => ok(format!("Copied {}", target), false),
            Err(error) => fail(error),
        };
    }

    if item.kind == ResultKind::Note {
        return match action {
            "save_note" => {
                let text = target.trim_start_matches("newnote:").trim().to_string();
                if text.is_empty() {
                    return fail("Type something after note.");
                }
                let id = state
                    .db
                    .lock()
                    .ok()
                    .and_then(|db| db.add_note(&text).ok())
                    .unwrap_or(0);
                state
                    .notes
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(
                        0,
                        crate::database::NoteRow {
                            id,
                            text: text.clone(),
                            created_at: chrono::Utc::now().timestamp(),
                        },
                    );
                ok("Note saved", false)
            }
            "delete_item" => {
                let id: i64 = item.id.trim_start_matches("note:").parse().unwrap_or(0);
                let _ = state.db.lock().map(|db| db.delete_note(id));
                state
                    .notes
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|row| row.id != id);
                ok("Note deleted", false)
            }
            _ => match copy(app, &target) {
                Ok(()) => ok("Note copied", false),
                Err(error) => fail(error),
            },
        };
    }

    if item.kind == ResultKind::Snippet {
        return match action {
            "save_snippet" => {
                let spec = target.trim_start_matches("newsnippet:");
                let Some((keyword, text)) = spec.split_once(':') else {
                    return fail("Say it like “snip keyword = text”.");
                };
                if keyword.trim().is_empty() || text.trim().is_empty() {
                    return fail("Say it like “snip keyword = text”.");
                }
                let _ = state
                    .db
                    .lock()
                    .map(|db| db.save_snippet(keyword.trim(), text.trim()));
                if let Ok(mut snippets) = state.snippets.write() {
                    *snippets = state
                        .db
                        .lock()
                        .ok()
                        .and_then(|db| db.load_snippets().ok())
                        .unwrap_or_default();
                }
                ok(format!("Snippet “{}” saved", keyword.trim()), false)
            }
            "delete_item" => {
                let id: i64 = item.id.trim_start_matches("snippet:").parse().unwrap_or(0);
                let _ = state.db.lock().map(|db| db.delete_snippet(id));
                state
                    .snippets
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|row| row.id != id);
                ok("Snippet deleted", false)
            }
            _ => {
                if !crate::clipboard::write_text(&target) {
                    return fail("Could not reach the clipboard. Try again.");
                }
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(170));
                    crate::input::send_paste();
                });
                update_usage(state, &item.id, query);
                ok("Pasted snippet", true)
            }
        };
    }

    if item.kind == ResultKind::Reminder {
        match action {
            "add_reminder" | "open" => {
                let spec = target.trim_start_matches("remind:");
                let Some((due, text)) = spec.split_once(':') else {
                    return fail("That reminder is malformed. Type it again.");
                };
                let Ok(due) = due.parse::<i64>() else {
                    return fail("That reminder is malformed. Type it again.");
                };
                let text = text.trim().to_string();
                if text.is_empty() {
                    return fail("Say what to remind you about.");
                }
                let id = state
                    .db
                    .lock()
                    .ok()
                    .and_then(|db| db.add_reminder(due, &text).ok())
                    .unwrap_or(0);
                state
                    .reminders
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(crate::database::ReminderRow { id, due, text: text.clone() });
                return ok(
                    format!("Reminder set {}", crate::reminders::describe_due(due)),
                    false,
                );
            }
            "start_timer" | "open" => {
                let secs: i64 = target.trim_start_matches("timer:").parse().unwrap_or(0);
                if secs <= 0 {
                    return fail("That timer is malformed. Type it again.");
                }
                let due = chrono::Utc::now().timestamp() + secs;
                let label = format!("{} timer", crate::reminders::human_seconds(secs as u64));
                state
                    .timers
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((due, label.clone()));
                let handle = app.clone();
                let name = label.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(secs as u64));
                    let _ = handle.emit("timer-due", &name);
                    crate::window::show(&handle);
                });
                return ok(format!("{label} started"), false);
            }
            "cancel_timer" | "delete_item" => {
                let due: i64 = target.trim_start_matches("timer:").parse().unwrap_or(0);
                let mut timers = state.timers.write().unwrap_or_else(|e| e.into_inner());
                let before = timers.len();
                timers.retain(|(at, _)| *at != due);
                return if timers.len() == before {
                    fail("That timer already finished.")
                } else {
                    ok("Timer cancelled", false)
                };
            }
            _ => return fail("That action is not available for reminders."),
        }
    }

    if item.kind == ResultKind::Clipboard {
        return match action {
            "delete_item" => {
                let id: i64 = item.id.trim_start_matches("clip:").parse().unwrap_or(0);
                let _ = state.db.lock().map(|db| db.delete_clipboard(id));
                state
                    .clipboard
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|row| row.id != id);
                ok("Removed from clipboard history", false)
            }
            _ => {
                if !crate::clipboard::write_text(&target) {
                    return fail("Could not reach the clipboard. Try again.");
                }
                // Pasting needs the launcher out of the way, so perform_action
                // hides the window as this thread counts down.
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(170));
                    crate::input::send_paste();
                });
                update_usage(state, &item.id, query);
                ok("Pasted", true)
            }
        };
    }

    if let Some(key) = action.strip_prefix("open_with:") {
        let browser = crate::browser::installed()
            .into_iter()
            .find(|candidate| candidate.key == key);
        return match browser {
            Some(browser) => match shell_execute("open", &browser.exe, Some(&target)) {
                Ok(()) => {
                    update_usage(state, &item.id, query);
                    ok(format!("Opened in {}", browser.label), true)
                }
                Err(error) => fail(error),
            },
            None => fail("That browser is no longer installed."),
        };
    }

    match action {
        "open" => {
            let result = match item.kind {
                ResultKind::Alias | ResultKind::Web => open_target(&target),
                _ => open_target(&target),
            };
            match result {
                Ok(()) => {
                    update_usage(state, &item.id, query);
                    ok("Opened", true)
                }
                Err(error) => fail(error),
            }
        }
        "run_admin" => match shell_execute("runas", &target, None) {
            Ok(()) => {
                update_usage(state, &item.id, query);
                ok("Running as administrator", true)
            }
            Err(error) => fail(error),
        },
        "reveal" => match reveal(&target) {
            Ok(()) => ok("Revealed in Explorer", true),
            Err(error) => fail(error),
        },
        "properties" => match shell_execute("properties", &target, None) {
            Ok(()) => ok("Properties opened", false),
            Err(error) => fail(error),
        },
        "open_with" => match shell_execute("openas", &target, None) {
            Ok(()) => ok("Open with…", false),
            Err(error) => fail(error),
        },
        "terminal_here" => match terminal_here(&target) {
            Ok(()) => {
                update_usage(state, &item.id, query);
                ok("Terminal opened", true)
            }
            Err(error) => fail(error),
        },
        "copy_path" | "copy_url" => match copy(app, &target) {
            Ok(()) => ok("Copied to clipboard", false),
            Err(error) => fail(error),
        },
        "copy_name" => match copy(app, &item.title) {
            Ok(()) => ok("Copied to clipboard", false),
            Err(error) => fail(error),
        },
        "copy_result" => match copy(app, &item.title) {
            Ok(()) => ok("Copied to clipboard", false),
            Err(error) => fail(error),
        },
        "delete" => {
            if target.is_empty() {
                return fail("This item has no file path.");
            }
            match trash::delete(&target) {
                Ok(()) => {
                    update_usage(state, &item.id, query);
                    ActionResult {
                        ok: true,
                        message: format!("Moved “{}” to the Recycle Bin", item.title),
                        close_window: false,
                        refresh: true,
                    }
                }
                Err(error) => fail(format!("Could not move to the Recycle Bin: {error}")),
            }
        }
        "pin" | "unpin" => {
            let pinned = action == "pin";
            if let Ok(db) = state.db.lock() {
                if let Err(error) = db.set_pinned(&item.id, pinned) {
                    return fail(format!("Could not update pin: {error}"));
                }
            }
            if let Ok(mut usage) = state.usage.write() {
                let entry = usage.entry(item.id.clone()).or_default();
                entry.pinned = pinned;
                if entry.last_used == 0 {
                    entry.last_used = chrono::Utc::now().timestamp();
                }
            }
            ActionResult {
                ok: true,
                message: if pinned {
                    format!("Pinned “{}”", item.title)
                } else {
                    format!("Unpinned “{}”", item.title)
                },
                close_window: false,
                refresh: true,
            }
        }
        _ => fail(format!("Unknown action: {action}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("flint-action-tests");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn zips_a_file_next_to_it() {
        let source = scratch("sample.txt");
        std::fs::write(&source, b"hello zip").unwrap();
        let archive = compress_to_zip(&source).expect("zip");
        assert!(archive.exists());
        assert_eq!(archive.extension().and_then(|e| e.to_str()), Some("zip"));
        // A second run must not silently overwrite the first archive.
        let again = compress_to_zip(&source).expect("zip again");
        assert_ne!(again, archive);
        assert!(again.exists());
        let _ = std::fs::remove_file(&again);
        std::fs::remove_file(&source).ok();
        std::fs::remove_file(&archive).ok();
    }

    #[test]
    fn converts_an_image_to_png() {
        let source = scratch("sample.bmp");
        let pixels = image::RgbImage::from_pixel(2, 2, image::Rgb([10, 20, 30]));
        pixels.save(&source).unwrap();
        let png = convert_to_png(&source).expect("png");
        assert_eq!(png.extension().and_then(|e| e.to_str()), Some("png"));
        assert!(png.exists());
        std::fs::remove_file(&source).ok();
        std::fs::remove_file(&png).ok();
    }

    #[test]
    fn refuses_to_overwrite_on_move() {
        let dir = std::env::temp_dir().join("flint-action-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("move-me.txt");
        std::fs::write(&source, b"one").unwrap();
        let taken = dir.join("move-me.txt");
        std::fs::write(&taken, b"two").unwrap();
        let moved = move_into(&source, Some(dir.clone())).expect("move");
        assert_ne!(moved, taken);
        assert!(moved.exists());
        std::fs::remove_file(&moved).ok();
        std::fs::remove_file(&taken).ok();
    }
}
