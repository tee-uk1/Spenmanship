//! Insert text at the cursor in whatever app is in front.

#[cfg(windows)]
mod windows;

use crate::settings::InsertMethod;
use anyhow::Result;

/// The text selected in the app in front, if any (for command mode).
pub fn copy_selection() -> Result<Option<String>> {
    #[cfg(windows)]
    {
        windows::wait_for_modifiers_released();
        windows::copy_selection()
    }
    #[cfg(not(windows))]
    anyhow::bail!("Command mode is only implemented on Windows so far")
}

pub fn insert_text(text: &str, method: InsertMethod) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        windows::wait_for_modifiers_released();
        match method {
            InsertMethod::Paste => match windows::paste(text) {
                Ok(()) => Ok(()),
                Err(e) => {
                    log::warn!("paste failed ({e:#}), typing instead");
                    windows::type_text(text)
                }
            },
            InsertMethod::Type => windows::type_text(text),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = method;
        anyhow::bail!("Text insertion is only implemented on Windows so far")
    }
}
