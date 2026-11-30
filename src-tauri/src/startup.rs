//! "Start with Windows": the MSIX startup task declared in
//! packaging\msix\AppxManifest.xml. Windows owns the on/off state (the user can
//! also change it in Settings > Apps > Startup), so we read it from there rather
//! than keeping our own copy. Only works in the installed package; a dev build
//! has no package identity and reports `Unavailable`.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StartupState {
    On,
    Off,
    /// Turned off in Windows Settings or Task Manager; only the user can turn it back on there.
    OffByUser,
    /// Set by an administrator's policy.
    OnByPolicy,
    OffByPolicy,
    /// Not running as an installed package (for example a dev build).
    Unavailable,
}

#[cfg(windows)]
mod imp {
    use super::StartupState;
    use windows::core::HSTRING;
    use windows::ApplicationModel::{StartupTask, StartupTaskState};

    /// Must match TaskId in AppxManifest.xml.
    const STARTUP_TASK_ID: &str = "SpenmanshipStartup";

    fn task() -> windows::core::Result<StartupTask> {
        StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.join()
    }

    fn map(s: StartupTaskState) -> StartupState {
        match s {
            StartupTaskState::Enabled => StartupState::On,
            StartupTaskState::DisabledByUser => StartupState::OffByUser,
            StartupTaskState::EnabledByPolicy => StartupState::OnByPolicy,
            StartupTaskState::DisabledByPolicy => StartupState::OffByPolicy,
            _ => StartupState::Off,
        }
    }

    pub fn state() -> StartupState {
        match task().and_then(|t| t.State()) {
            Ok(s) => map(s),
            Err(e) => {
                log::debug!("startup task unavailable: {e}");
                StartupState::Unavailable
            }
        }
    }

    pub fn set(on: bool) -> StartupState {
        let result = task().and_then(|t| {
            if on {
                t.RequestEnableAsync()?.join().map(map)
            } else {
                t.Disable()?;
                t.State().map(map)
            }
        });
        result.unwrap_or_else(|e| {
            log::warn!("could not change the startup task: {e}");
            state()
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::StartupState;
    pub fn state() -> StartupState {
        StartupState::Unavailable
    }
    pub fn set(_on: bool) -> StartupState {
        StartupState::Unavailable
    }
}

pub use imp::{set, state};
