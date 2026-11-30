//! Spenmanship: free, private, offline voice dictation.

pub mod audio;
pub mod cleanup;
pub mod context;
mod commands;
mod dictation;
pub mod hardware;
mod indicator;
pub mod insert;
pub mod learn;
pub mod llm;
pub mod models;
pub mod personal;
pub mod settings;
mod startup;
mod state;
pub mod store;
pub mod styles;
pub mod stt;

use state::AppState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Register the dictation shortcut and, when command mode is on, the command
/// shortcut, replacing any previous ones.
pub(crate) fn register_hotkeys(app: &AppHandle, s: &settings::Settings) -> anyhow::Result<()> {
    let gs = app.global_shortcut();
    gs.unregister_all()?;
    let register = |hotkey: &str| {
        gs.register(hotkey)
            .map_err(|e| anyhow::anyhow!("Could not use the shortcut \"{hotkey}\": {e}. It may be taken by another app."))
    };
    register(&s.hotkey)?;
    if s.command_mode {
        if s.command_hotkey.eq_ignore_ascii_case(&s.hotkey) {
            anyhow::bail!("The command shortcut must be different from the dictation shortcut");
        }
        register(&s.command_hotkey)?;
    }
    Ok(())
}

/// Command-mode shortcuts to try, in order, while the user hasn't chosen one.
const COMMAND_KEYS: [&str; 3] = ["Ctrl+Alt+Space", "Ctrl+Shift+Alt+Space", "Alt+Shift+Space"];

/// Register the shortcuts at startup. If the standard command shortcut is
/// taken by another app, try the next one, so command mode works out of the box.
fn setup_hotkeys(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut s = state.settings.read().clone();
    let mut result = register_hotkeys(app, &s);
    if result.is_err() && s.command_mode && COMMAND_KEYS.contains(&s.command_hotkey.as_str()) {
        for key in COMMAND_KEYS.iter().filter(|k| **k != s.command_hotkey) {
            let mut next = s.clone();
            next.command_hotkey = key.to_string();
            if register_hotkeys(app, &next).is_ok() {
                log::info!("command shortcut {} is taken; using {key}", s.command_hotkey);
                s = next;
                let _ = s.save(&state.data_dir);
                *state.settings.write() = s.clone();
                result = Ok(());
                break;
            }
        }
    }
    if let Err(e) = &result {
        log::error!("{e:#}");
        // Make sure dictation works even if the command shortcut doesn't.
        let _ = register_hotkeys(app, &settings::Settings { command_mode: false, ..s });
    }
    *state.hotkey_error.write() = result.err().map(|e| format!("{e:#}"));
}

/// Which of our shortcuts this is.
fn which_key(app: &AppHandle, shortcut: &Shortcut) -> dictation::Key {
    let state = app.state::<AppState>();
    let command = state.settings.read().command_hotkey.parse::<Shortcut>().ok();
    if command.is_some_and(|c| c.id() == shortcut.id()) {
        dictation::Key::Command
    } else {
        dictation::Key::Dictate
    }
}

/// Log to the terminal (when there is one) and to spenmanship.log in the app's
/// data folder, replaced on each start. Only technical events go in it (timings,
/// errors), never dictated text.
fn init_logging() {
    use std::io::Write;
    struct Both(Option<std::fs::File>);
    impl Write for Both {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let _ = std::io::stderr().write_all(buf);
            if let Some(f) = &mut self.0 {
                let _ = f.write_all(buf);
                let _ = f.flush();
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let file = std::env::var_os("LOCALAPPDATA").and_then(|d| {
        let dir = std::path::Path::new(&d).join("app.spenmanship.desktop");
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::File::create(dir.join("spenmanship.log")).ok()
    });
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,whisper_rs=warn"))
        .target(env_logger::Target::Pipe(Box::new(Both(file))))
        .init();
    // A crash in a background thread would otherwise vanish without a trace.
    std::panic::set_hook(Box::new(|info| log::error!("crash: {info}")));
}

pub fn run() {
    init_logging();

    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let key = which_key(app, shortcut);
                    match event.state {
                        ShortcutState::Pressed => dictation::on_hotkey_pressed(app, key),
                        ShortcutState::Released => dictation::on_hotkey_released(app, key),
                    }
                })
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let hw = hardware::detect();
            log::info!("hardware: {hw:?}");
            let state = AppState::new(data_dir, hw);
            log::info!("startup: settings and database ready");
            {
                let mut s = state.settings.write();
                if s.tier.is_none() {
                    s.tier = Some(state.hardware.tier);
                }
                // If no model is chosen yet but one is installed (downloaded or
                // shipped with the app), use it. Prefer the one recommended for this PC.
                let pick = |models: &mut dyn Iterator<Item = &'static models::ModelInfo>, recommended: &str| {
                    let installed: Vec<_> = models.filter(|m| models::is_installed(&state.models_dir, m)).collect();
                    installed.iter().find(|m| m.id == recommended).or(installed.first()).map(|m| m.id.clone())
                };
                if s.model.is_none() {
                    s.model = pick(&mut models::speech_models(), &state.hardware.recommended_model);
                }
                if s.llm_model.is_none() {
                    s.llm_model = pick(&mut models::llm_models(), &state.hardware.recommended_llm);
                }
                // AI tidy-up starts on, except on low-memory PCs (spec §1.5, Lite tier).
                if s.ai_tidy.is_none() {
                    s.ai_tidy = Some(state.hardware.tier != settings::Tier::Lite);
                }
                let _ = s.save(&state.data_dir);
                let _ = state.store.prune_history(s.history_keep.days());
            }
            let needs_setup = {
                let s = state.settings.read();
                !s.first_run_done || s.model.is_none()
            };
            app.manage(state);

            let handle = app.handle().clone();
            setup_hotkeys(&handle);
            log::info!("startup: shortcuts registered");
            indicator::setup(&handle);
            log::info!("startup: indicator ready");
            dictation::load_engine(&handle);
            dictation::load_llm(&handle);

            // Tray icon
            let open = MenuItem::with_id(app, "open", "Open Spenmanship", true, None::<&str>)?;
            let fix = MenuItem::with_id(app, "fix", "Fix last dictation…", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &fix, &quit])?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .tooltip("Spenmanship — hold your shortcut to dictate")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "fix" => {
                        show_main_window(app);
                        let _ = app.emit_to("main", "fix-last", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            log::info!("startup: tray icon ready");

            if needs_setup || cfg!(debug_assertions) {
                show_main_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window keeps Spenmanship running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_overview,
            commands::save_settings,
            commands::list_microphones,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
            commands::select_model,
            commands::list_dictionary,
            commands::add_dictionary_word,
            commands::delete_dictionary_word,
            commands::list_snippets,
            commands::add_snippet,
            commands::delete_snippet,
            commands::search_history,
            commands::delete_history,
            commands::clear_history,
            commands::recent_apps,
            commands::get_startup,
            commands::set_startup,
            commands::default_app_styles,
            commands::fix_dictation,
            commands::learn_word,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spenmanship");
}
