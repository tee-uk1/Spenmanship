//! Commands the settings window can call.

use crate::audio::{self, InputDevice};
use crate::dictation;
use crate::hardware::Hardware;
use crate::models::{self, ModelInfo};
use crate::learn::{self, Suggestion};
use crate::settings::{LearnWords, Settings};
use crate::state::{AppState, EngineStatus};
use crate::store::{DictionaryWord, HistoryItem, Snippet};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize)]
pub struct ModelEntry {
    #[serde(flatten)]
    pub info: ModelInfo,
    pub installed: bool,
    /// Shipped with the app (so it can't be deleted).
    pub bundled: bool,
    pub downloading: bool,
    pub recommended: bool,
}

#[derive(Serialize)]
pub struct Overview {
    pub settings: Settings,
    pub hardware: Hardware,
    pub models: Vec<ModelEntry>,
    pub engine: EngineStatus,
    pub llm: EngineStatus,
    pub microphones: Vec<InputDevice>,
    pub models_dir: String,
    /// A shortcut that couldn't be registered at startup.
    pub hotkey_error: Option<String>,
}

fn model_entries(state: &AppState) -> Vec<ModelEntry> {
    let downloading = state.downloads.lock();
    models::registry()
        .iter()
        .map(|m| ModelEntry {
            installed: models::is_installed(&state.models_dir, m),
            bundled: models::is_bundled(m),
            downloading: downloading.contains_key(&m.id),
            recommended: m.id == state.hardware.recommended_model || m.id == state.hardware.recommended_llm,
            info: m.clone(),
        })
        .collect()
}

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> Overview {
    let microphones = audio::list_input_devices();
    log::debug!("found {} microphones", microphones.len());
    Overview {
        settings: state.settings.read().clone(),
        hardware: state.hardware.clone(),
        models: model_entries(&state),
        engine: state.engine_status.read().clone(),
        llm: state.llm_status.read().clone(),
        microphones,
        models_dir: state.models_dir.display().to_string(),
        hotkey_error: state.hotkey_error.read().clone(),
    }
}

#[tauri::command]
pub fn list_microphones() -> Vec<InputDevice> {
    audio::list_input_devices()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let old = state.settings.read().clone();
    let keys_changed = settings.hotkey != old.hotkey
        || settings.command_hotkey != old.command_hotkey
        || settings.command_mode != old.command_mode;
    if keys_changed {
        if let Err(e) = crate::register_hotkeys(&app, &settings) {
            let _ = crate::register_hotkeys(&app, &old);
            return Err(err(e));
        }
        *state.hotkey_error.write() = None;
    }
    settings.save(&state.data_dir).map_err(|e| format!("Could not save settings: {e:#}"))?;
    *state.settings.write() = settings.clone();
    if settings.model != old.model {
        dictation::load_engine(&app);
    }
    if settings.ai_tidy != old.ai_tidy || settings.llm_model != old.llm_model || settings.command_mode != old.command_mode {
        dictation::load_llm(&app);
    }
    if settings.history_keep != old.history_keep {
        state.store.prune_history(settings.history_keep.days()).map_err(err)?;
    }
    Ok(settings)
}

/// Use an installed model: a speech model, or the AI tidy-up model.
#[tauri::command]
pub fn select_model(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let info = models::find(&id).ok_or("Unknown model")?;
    if !models::is_installed(&state.models_dir, info) {
        return Err("Download this model first".into());
    }
    {
        let mut s = state.settings.write();
        if info.is_llm() {
            s.llm_model = Some(id);
        } else {
            s.model = Some(id);
        }
        s.save(&state.data_dir).map_err(err)?;
    }
    if info.is_llm() {
        dictation::load_llm(&app);
    } else {
        dictation::load_engine(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn download_model(app: AppHandle, id: String) -> Result<(), String> {
    let info = models::find(&id).ok_or("Unknown model")?.clone();
    let state = app.state::<AppState>();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut d = state.downloads.lock();
        if d.contains_key(&id) {
            return Ok(());
        }
        d.insert(id.clone(), cancel.clone());
    }
    let models_dir = state.models_dir.clone();
    let progress_app = app.clone();
    let result = models::download(&models_dir, &info, cancel, move |p| {
        let _ = progress_app.emit("model-download", p);
    })
    .await;
    state.downloads.lock().remove(&id);
    result.map_err(err)?;

    // First model of its kind: start using it straight away.
    let use_it = {
        let mut s = state.settings.write();
        let current = if info.is_llm() { &mut s.llm_model } else { &mut s.model };
        let no_working_model = current
            .as_deref()
            .and_then(models::find)
            .is_none_or(|m| !models::is_installed(&models_dir, m));
        if no_working_model {
            *current = Some(id.clone());
            let _ = s.save(&state.data_dir);
        }
        no_working_model
    };
    if use_it {
        if info.is_llm() {
            dictation::load_llm(&app);
        } else {
            dictation::load_engine(&app);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn cancel_download(state: State<'_, AppState>, id: String) {
    if let Some(flag) = state.downloads.lock().get(&id) {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub fn delete_model(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let info = models::find(&id).ok_or("Unknown model")?;
    let in_use = {
        let s = state.settings.read();
        let current = if info.is_llm() { &s.llm_model } else { &s.model };
        current.as_deref() == Some(id.as_str())
    };
    if in_use {
        // Release the file before deleting it.
        if info.is_llm() {
            *state.llm.write() = None;
        } else {
            *state.engine.write() = None;
        }
    }
    models::delete(&state.models_dir, info).map_err(|e| format!("Could not delete the model: {e:#}"))?;
    if in_use {
        {
            let mut s = state.settings.write();
            let next = |mut it: Box<dyn Iterator<Item = &'static ModelInfo>>| {
                it.find(|m| models::is_installed(&state.models_dir, m)).map(|m| m.id.clone())
            };
            if info.is_llm() {
                s.llm_model = next(Box::new(models::llm_models()));
            } else {
                s.model = next(Box::new(models::speech_models()));
            }
            let _ = s.save(&state.data_dir);
        }
        if info.is_llm() {
            dictation::load_llm(&app);
        } else {
            dictation::load_engine(&app);
        }
    }
    Ok(())
}

// ---- Dictionary ----------------------------------------------------------------

#[tauri::command]
pub fn list_dictionary(state: State<'_, AppState>) -> Result<Vec<DictionaryWord>, String> {
    state.store.dictionary().map_err(err)
}

#[tauri::command]
pub fn add_dictionary_word(
    state: State<'_, AppState>,
    phrase: String,
    sounds_like: String,
) -> Result<Vec<DictionaryWord>, String> {
    state.store.add_word(&phrase, &sounds_like).map_err(err)?;
    state.store.dictionary().map_err(err)
}

#[tauri::command]
pub fn delete_dictionary_word(state: State<'_, AppState>, id: i64) -> Result<Vec<DictionaryWord>, String> {
    state.store.delete_word(id).map_err(err)?;
    state.store.dictionary().map_err(err)
}

// ---- Snippets ------------------------------------------------------------------

#[tauri::command]
pub fn list_snippets(state: State<'_, AppState>) -> Result<Vec<Snippet>, String> {
    state.store.snippets().map_err(err)
}

#[tauri::command]
pub fn add_snippet(state: State<'_, AppState>, trigger: String, body: String) -> Result<Vec<Snippet>, String> {
    state.store.add_snippet(&trigger, &body).map_err(err)?;
    state.store.snippets().map_err(err)
}

#[tauri::command]
pub fn delete_snippet(state: State<'_, AppState>, id: i64) -> Result<Vec<Snippet>, String> {
    state.store.delete_snippet(id).map_err(err)?;
    state.store.snippets().map_err(err)
}

// ---- History -------------------------------------------------------------------

#[tauri::command]
pub fn search_history(state: State<'_, AppState>, query: String) -> Result<Vec<HistoryItem>, String> {
    state.store.search_history(&query, 200).map_err(err)
}

#[tauri::command]
pub fn delete_history(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    state.store.delete_history(id).map_err(err)
}

// ---- Learning from corrections -------------------------------------------------

#[derive(Serialize)]
pub struct FixResult {
    /// Dictionary entries to offer the user.
    pub suggestions: Vec<Suggestion>,
    /// Entries already added (when set to add without asking).
    pub added: Vec<Suggestion>,
}

/// Save the user's corrected version of a dictation and learn from it.
#[tauri::command]
pub fn fix_dictation(state: State<'_, AppState>, id: i64, text: String) -> Result<FixResult, String> {
    let item = state.store.history_item(id).map_err(err)?.ok_or("That dictation is no longer in History")?;
    state.store.update_history_text(id, text.trim_end()).map_err(err)?;
    let learn = state.settings.read().learn_words;
    if learn == LearnWords::Off {
        return Ok(FixResult { suggestions: vec![], added: vec![] });
    }
    let dictionary = state.store.dictionary().map_err(err)?;
    let found = learn::suggest(&item.text, &text, &dictionary);
    if learn == LearnWords::AutoAdd {
        for s in &found {
            state.store.learn_word(&s.phrase, &s.sounds_like).map_err(err)?;
        }
        return Ok(FixResult { suggestions: vec![], added: found });
    }
    Ok(FixResult { suggestions: found, added: vec![] })
}

/// Accept a suggested dictionary entry.
#[tauri::command]
pub fn learn_word(state: State<'_, AppState>, phrase: String, sounds_like: String) -> Result<(), String> {
    state.store.learn_word(&phrase, &sounds_like).map_err(err)
}

// ---- Start with Windows ------------------------------------------------------------

// Async so the WinRT calls run off the main thread.
#[tauri::command]
pub async fn get_startup() -> crate::startup::StartupState {
    tauri::async_runtime::spawn_blocking(crate::startup::state).await.unwrap_or(crate::startup::StartupState::Unavailable)
}

#[tauri::command]
pub async fn set_startup(on: bool) -> crate::startup::StartupState {
    tauri::async_runtime::spawn_blocking(move || crate::startup::set(on))
        .await
        .unwrap_or(crate::startup::StartupState::Unavailable)
}

// ---- Styles --------------------------------------------------------------------

#[tauri::command]
pub fn recent_apps(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.store.recent_apps(30).map_err(err)
}

#[tauri::command]
pub fn default_app_styles() -> Vec<crate::styles::AppStyle> {
    crate::styles::default_app_styles()
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.store.clear_history().map_err(err)
}
