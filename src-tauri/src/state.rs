//! Shared application state.

use crate::audio::Recorder;
use crate::context::ForegroundApp;
use crate::hardware::Hardware;
use crate::settings::Settings;
use crate::stt::SpeechEngine;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum EngineStatus {
    /// No speech model chosen or downloaded yet.
    NoModel,
    Loading(String),
    Ready(String),
    Error(String),
}

#[derive(Debug, Clone, Copy)]
pub enum Phase {
    Idle,
    Recording { started: Instant, hands_free: bool },
    Processing,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub settings: RwLock<Settings>,
    pub hardware: Hardware,
    pub recorder: Recorder,
    pub engine: RwLock<Option<Arc<dyn SpeechEngine>>>,
    pub engine_status: RwLock<EngineStatus>,
    pub phase: Mutex<Phase>,
    /// The app the user was in when they pressed the hotkey.
    pub target: Mutex<ForegroundApp>,
    pub downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Bumped every time the indicator changes, so stale "hide" timers do nothing.
    pub indicator_gen: AtomicU64,
}

impl AppState {
    pub fn new(data_dir: PathBuf, hardware: Hardware) -> Self {
        let models_dir = data_dir.join("models");
        let settings = Settings::load(&data_dir);
        Self {
            data_dir,
            models_dir,
            settings: RwLock::new(settings),
            hardware,
            recorder: Recorder::default(),
            engine: RwLock::new(None),
            engine_status: RwLock::new(EngineStatus::NoModel),
            phase: Mutex::new(Phase::Idle),
            target: Mutex::new(ForegroundApp::default()),
            downloads: Mutex::new(HashMap::new()),
            indicator_gen: AtomicU64::new(0),
        }
    }
}
