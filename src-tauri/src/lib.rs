//! Spenmanship: free, private, offline voice dictation.

pub mod audio;
pub mod cleanup;
pub mod context;
mod commands;
mod dictation;
pub mod hardware;
mod indicator;
pub mod insert;
pub mod llm;
pub mod models;
pub mod personal;
pub mod settings;
mod state;
pub mod store;
pub mod stt;

use state::AppState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Register the push-to-talk shortcut, replacing any previous one.
pub(crate) fn register_hotkey(app: &AppHandle, hotkey: &str) -> anyhow::Result<()> {
    let gs = app.global_shortcut();
    gs.unregister_all()?;
    gs.register(hotkey)
        .map_err(|e| anyhow::anyhow!("Could not use the shortcut \"{hotkey}\": {e}. It may be taken by another app."))?;
    Ok(())
}

pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,whisper_rs=warn")).init();

    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| match event.state {
                    ShortcutState::Pressed => dictation::on_hotkey_pressed(app),
                    ShortcutState::Released => dictation::on_hotkey_released(app),
                })
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let hw = hardware::detect();
            log::info!("hardware: {hw:?}");
            let state = AppState::new(data_dir, hw);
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
            let hotkey = state.settings.read().hotkey.clone();
            let needs_setup = {
                let s = state.settings.read();
                !s.first_run_done || s.model.is_none()
            };
            app.manage(state);

            let handle = app.handle().clone();
            if let Err(e) = register_hotkey(&handle, &hotkey) {
                log::error!("{e:#}");
            }
            indicator::setup(&handle);
            dictation::load_engine(&handle);
            dictation::load_llm(&handle);

            // Tray icon
            let open = MenuItem::with_id(app, "open", "Open Spenmanship", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .tooltip("Spenmanship — hold your shortcut to dictate")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spenmanship");
}
