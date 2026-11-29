use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

pub static QUITTING: AtomicBool = AtomicBool::new(false);

/// Bumped on every show, so a pending animated close cannot hide a window that
/// was reopened in the meantime.
static REVEAL: AtomicU64 = AtomicU64::new(0);

/// True between the closing shape and the actual hide, so Alt+Space during
/// that window reopens instead of being swallowed as another close.
static EXITING: AtomicBool = AtomicBool::new(false);

/// Windows 11 paints a 1px accent-coloured frame around every top-level
/// window and rounds the frame to its own radius. Both fight a transparent
/// launcher whose shape is drawn in CSS, so hand the shape to CSS only.
#[cfg(windows)]
pub fn polish_frame(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    let Ok(handle) = window.hwnd() else {
        return;
    };
    let hwnd = handle.0 as windows_sys::Win32::Foundation::HWND;

    // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_DONOTROUND = 1.
    let no_round: u32 = 1;
    // DWMWA_BORDER_COLOR = 34, DWMWA_COLOR_NONE = 0xFFFFFFFE.
    let no_border: u32 = 0xFFFF_FFFE;

    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            33,
            &no_round as *const u32 as *const std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            34,
            &no_border as *const u32 as *const std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn polish_frame(_window: &tauri::WebviewWindow) {}

/// Applies the user's window-position preference. "top" is the launcher
/// convention: horizontally centered, a fifth of the way down the monitor.
fn place(window: &tauri::WebviewWindow, settings: &crate::settings::Settings) {
    match settings.window_position.as_str() {
        "remember" if settings.last_x != 0 || settings.last_y != 0 => {
            let _ = window.set_position(tauri::PhysicalPosition::new(
                settings.last_x,
                settings.last_y,
            ));
        }
        "top" => {
            let monitor = window.current_monitor().ok().flatten();
            let Some(monitor) = monitor else {
                let _ = window.center();
                return;
            };
            let size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(808, 608));
            let screen = monitor.size();
            let origin = monitor.position();
            let x = origin.x + ((screen.width as i32 - size.width as i32) / 2).max(0);
            let y = origin.y + (screen.height as f32 * 0.18) as i32;
            let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
        }
        _ => {
            let _ = window.center();
        }
    }
}

/// Persists the window position when the user chose "remember last position".
pub fn remember_position(app: &AppHandle) {
    let state = app.state::<crate::state::AppState>();
    let mut settings = state.settings.write().unwrap();
    if settings.window_position != "remember" {
        return;
    }
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(position) = window.outer_position() else {
        return;
    };
    if settings.last_x == position.x && settings.last_y == position.y {
        return;
    }
    settings.last_x = position.x;
    settings.last_y = position.y;
    let snapshot = settings.clone();
    drop(settings);
    let _ = crate::settings::save(app, &snapshot);
}

/// Re-applies the position preference without showing the window, so the
/// Settings toggle takes effect immediately.
pub fn reposition(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let settings = app
            .state::<crate::state::AppState>()
            .settings
            .read()
            .unwrap()
            .clone();
        if window.is_visible().unwrap_or(false) {
            place(&window, &settings);
        }
    }
}

pub fn show(app: &AppHandle) {
    EXITING.store(false, Ordering::SeqCst);
    REVEAL.fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        polish_frame(&window);
        let settings = app
            .state::<crate::state::AppState>()
            .settings
            .read()
            .unwrap()
            .clone();
        place(&window, &settings);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = app.emit("launcher-shown", ());
    }
    crate::commands::spawn_browser_refresh(app);
}

pub fn hide(app: &AppHandle) {
    remember_position(app);
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let settings = app
        .state::<crate::state::AppState>()
        .settings
        .read()
        .unwrap()
        .clone();
    let animated = settings.motion != "off"
        && settings.reveal != "none"
        && window.is_visible().unwrap_or(false);
    if !animated {
        EXITING.store(false, Ordering::SeqCst);
        let _ = window.hide();
        return;
    }

    // Let the webview play the closing shape first; the hide lands after it.
    let delay = settings.reveal_ms.clamp(80, 500);
    let generation = REVEAL.load(Ordering::SeqCst);
    EXITING.store(true, Ordering::SeqCst);
    let _ = app.emit("launcher-hide", delay);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay as u64));
        if REVEAL.load(Ordering::SeqCst) == generation {
            let _ = window.hide();
            EXITING.store(false, Ordering::SeqCst);
        }
    });
}

pub fn toggle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let focused = window.is_focused().unwrap_or(false);
        if visible && focused && !EXITING.load(Ordering::SeqCst) {
            hide(app);
        } else {
            show(app);
        }
    }
}

pub fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::SeqCst);
    app.exit(0);
}
