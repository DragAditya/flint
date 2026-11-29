mod actions;
mod answers;
mod browser;
mod clipboard;
mod commands;
mod database;
mod emoji;
mod icons;
mod indexer;
mod input;
mod matcher;
mod models;
mod query;
mod reminders;
mod settings;
mod state;
mod update;
mod window;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::ShortcutState;

use state::AppState;

/// Checks due reminders every 20 seconds. Due rows are removed and announced.
fn spawn_reminder_ticker(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let state = app.state::<AppState>();
        let now = chrono::Utc::now().timestamp();
        let due: Vec<database::ReminderRow> = {
            let mut reminders = state.reminders.write().unwrap_or_else(|e| e.into_inner());
            let mut due = Vec::new();
            let mut index = 0;
            while index < reminders.len() {
                if reminders[index].due <= now {
                    due.push(reminders.remove(index));
                } else {
                    index += 1;
                }
            }
            due
        };
        if due.is_empty() {
            continue;
        }
        for row in &due {
            let _ = state.db.lock().map(|db| db.delete_reminder(row.id));
        }
        for row in due {
            let _ = app.emit("reminder-due", &row.text);
            window::show(&app);
        }
    });
}

fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Flint", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let rebuild = MenuItem::with_id(app, "rebuild", "Rebuild index", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Flint", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &settings_item, &rebuild, &quit])?;

    let mut builder = TrayIconBuilder::with_id("flint-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Flint — Alt+Space")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                window::show(app);
                let _ = app.emit("focus-input", ());
            }
            "settings" => {
                window::show(app);
                let _ = app.emit("open-settings", ());
            }
            "rebuild" => {
                commands::spawn_index_build(app);
            }
            "quit" => window::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
                let _ = tray.app_handle().emit("focus-input", ());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            window::show(app);
            let _ = app.emit("focus-input", ());
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let state = app.state::<AppState>();
                    let selection = state
                        .settings
                        .read()
                        .unwrap()
                        .selection_hotkey
                        .clone();
                    let is_selection = !selection.is_empty()
                        && settings::parse_shortcut(&selection)
                            .map(|parsed| parsed == *shortcut)
                            .unwrap_or(false);
                    if !is_selection {
                        window::toggle(app);
                        return;
                    }
                    let handle = app.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(90));
                        let Some(text) = clipboard::capture_selection() else {
                            let _ = handle.emit("selection-empty", ());
                            window::show(&handle);
                            return;
                        };
                        window::show(&handle);
                        let _ = handle.emit("set-query", text);
                    });
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            settings::migrate_legacy_data(&handle);
            let loaded = settings::load(&handle);
            let data_dir = settings::data_dir(&handle);

            let db = database::Database::open(&data_dir)
                .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
            let usage = db.load_usage().unwrap_or_default();
            let _ = db.prune_history(loaded.history_retention_days);

            app.manage(AppState::new(db, loaded.clone(), usage));
            {
                let state = app.state::<AppState>();
                let _ = state.app.set(handle.clone());
            }
            commands::spawn_index_build(&handle);

            let (hotkey, warning, selection) = settings::register_all(
                &handle,
                &loaded.hotkey,
                &loaded.selection_hotkey,
            );
            if let Some(warning) = warning {
                eprintln!("Flint: {warning}");
            }
            if hotkey != loaded.hotkey || selection != loaded.selection_hotkey {
                let mut updated = loaded.clone();
                updated.hotkey = hotkey;
                updated.selection_hotkey = selection;
                let _ = settings::save(&handle, &updated);
                let state = handle.state::<AppState>();
                *state.settings.write().unwrap() = updated;
            }

            crate::clipboard::spawn_monitor(handle.clone());
            spawn_reminder_ticker(handle.clone());

            setup_tray(&handle)?;
            if let Some(tray) = handle.tray_by_id("flint-tray") {
                let _ = tray.set_visible(loaded.show_tray);
            }

            if let Some(main) = app.get_webview_window("main") {
                window::polish_frame(&main);
                let win = main.clone();
                main.on_window_event(move |event| match event {
                    tauri::WindowEvent::Focused(false) => {
                        let app = win.app_handle();
                        let settings = app
                            .state::<AppState>()
                            .settings
                            .read()
                            .unwrap()
                            .clone();
                        if settings.hide_on_blur && settings.close_behavior == "hide" {
                            crate::window::hide(&app);
                        }
                    }
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        if !window::QUITTING.load(std::sync::atomic::Ordering::SeqCst) {
                            api.prevent_close();
                            let _ = win.hide();
                        }
                    }
                    _ => {}
                });

                if !loaded.start_hidden || !loaded.onboarding_done {
                    window::show(&handle);
                }
            }

            let _ = handle.emit("app-ready", ());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::icon_data,
            commands::get_clipboard,
            commands::clear_clipboard,
            commands::get_index_status,
            commands::rebuild_index,
            commands::perform_action,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::get_app_info,
            commands::get_recent_queries,
            commands::get_history,
            commands::get_browser_history,
            commands::detected_browsers,
            commands::clear_history,
            commands::reset_usage,
            commands::set_pinned,
            commands::complete_onboarding,
            commands::open_data_dir,
            commands::open_link,
            commands::check_for_update,
            commands::install_update,
            commands::hide_window,
            commands::show_window,
            commands::toggle_window,
            commands::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
