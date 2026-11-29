//! Commands the settings window can call.

use crate::audio::{self, InputDevice};
use crate::dictation;
use crate::hardware::Hardware;
use crate::models::{self, ModelInfo};
use crate::settings::Settings;
use crate::state::{AppState, EngineStatus};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize)]
pub struct ModelEntry {
    #[serde(flatten)]
    pub info: ModelInfo,
    pub installed: bool,
    pub downloading: bool,
    pub recommended: bool,
}

#[derive(Serialize)]
pub struct Overview {
    pub settings: Settings,
    pub hardware: Hardware,
    pub models: Vec<ModelEntry>,
    pub engine: EngineStatus,
    pub microphones: Vec<InputDevice>,
    pub models_dir: String,
}

fn model_entries(state: &AppState) -> Vec<ModelEntry> {
    let downloading = state.downloads.lock();
    models::registry()
        .iter()
        .map(|m| ModelEntry {
            installed: models::is_installed(&state.models_dir, m),
            downloading: downloading.contains_key(&m.id),
            recommended: m.id == state.hardware.recommended_model,
            info: m.clone(),
        })
        .collect()
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> Overview {
    Overview {
        settings: state.settings.read().clone(),
        hardware: state.hardware.clone(),
        models: model_entries(&state),
        engine: state.engine_status.read().clone(),
        microphones: audio::list_input_devices(),
        models_dir: state.models_dir.display().to_string(),
    }
}

#[tauri::command]
pub fn list_microphones() -> Vec<InputDevice> {
    audio::list_input_devices()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let old = state.settings.read().clone();
    if settings.hotkey != old.hotkey {
        if let Err(e) = crate::register_hotkey(&app, &settings.hotkey) {
            let _ = crate::register_hotkey(&app, &old.hotkey);
            return Err(format!("{e:#}"));
        }
    }
    let model_changed = settings.model != old.model;
    settings.save(&state.data_dir).map_err(|e| format!("Could not save settings: {e:#}"))?;
    *state.settings.write() = settings.clone();
    if model_changed {
        dictation::load_engine(&app);
    }
    Ok(settings)
}

#[tauri::command]
pub fn select_model(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let info = models::find(&id).ok_or("Unknown model")?;
    if !models::is_installed(&state.models_dir, info) {
        return Err("Download this model first".into());
    }
    {
        let mut s = state.settings.write();
        s.model = Some(id);
        s.save(&state.data_dir).map_err(|e| e.to_string())?;
    }
    dictation::load_engine(&app);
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

    match result {
        Ok(_) => {
            // First model downloaded: start using it straight away.
            let use_it = {
                let mut s = state.settings.write();
                let no_working_model = s
                    .model
                    .as_deref()
                    .and_then(models::find)
                    .is_none_or(|m| !models::is_installed(&models_dir, m));
                if no_working_model {
                    s.model = Some(id.clone());
                    let _ = s.save(&state.data_dir);
                }
                no_working_model
            };
            if use_it {
                dictation::load_engine(&app);
            }
            Ok(())
        }
        Err(e) => Err(format!("{e:#}")),
    }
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
    let in_use = state.settings.read().model.as_deref() == Some(id.as_str());
    if in_use {
        *state.engine.write() = None;
    }
    models::delete(&state.models_dir, info).map_err(|e| format!("Could not delete the model: {e:#}"))?;
    if in_use {
        let mut s = state.settings.write();
        s.model = models::registry()
            .iter()
            .find(|m| models::is_installed(&state.models_dir, m))
            .map(|m| m.id.clone());
        let _ = s.save(&state.data_dir);
        drop(s);
        dictation::load_engine(&app);
    }
    Ok(())
}
