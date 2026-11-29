//! Windows text insertion: clipboard + Ctrl+V (then restore the clipboard),
//! with typed Unicode keystrokes as the fallback.

use anyhow::{anyhow, Result};
use arboard::{Clipboard, SetExtWindows};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_V, VK_LCONTROL, VK_C,
};

/// The hotkey's modifier keys may still be held when we are ready to insert;
/// Ctrl+Shift+V would do something else, so wait (briefly) until they are up.
pub fn wait_for_modifiers_released() {
    let keys = [
        VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU,
        VK_RMENU, VK_LWIN, VK_RWIN,
    ];
    let deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < deadline {
        let any_down = keys
            .iter()
            .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } as u16 & 0x8000 != 0);
        if !any_down {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(30));
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode(unit: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: unit,
                dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(anyhow!("Windows blocked the simulated keystrokes"));
    }
    Ok(())
}

enum Saved {
    Text(String),
    Image(arboard::ImageData<'static>),
    Nothing,
}

pub fn paste(text: &str) -> Result<()> {
    let mut cb = Clipboard::new().map_err(|e| anyhow!("clipboard unavailable: {e}"))?;
    let saved = save(&mut cb);

    let windows_text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    // Keep dictated text out of Windows clipboard history (Win+V), cloud sync,
    // and clipboard manager apps (which honour the "monitoring" flag).
    cb.set()
        .exclude_from_monitoring()
        .exclude_from_history()
        .exclude_from_cloud()
        .text(windows_text)
        .map_err(|e| anyhow!("could not write to the clipboard: {e}"))?;
    std::thread::sleep(Duration::from_millis(20));

    send(&[key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)])?;

    // Give the target app time to read the clipboard before restoring it.
    std::thread::sleep(Duration::from_millis(350));
    restore(&mut cb, saved);
    Ok(())
}

/// Copy the text selected in the app in front (Ctrl+C), then put the user's
/// clipboard back as it was. `None` if nothing is selected.
pub fn copy_selection() -> Result<Option<String>> {
    let mut cb = Clipboard::new().map_err(|e| anyhow!("clipboard unavailable: {e}"))?;
    let saved = save(&mut cb);
    // Start empty, so an unchanged clipboard can't be mistaken for the selection.
    cb.clear().map_err(|e| anyhow!("could not use the clipboard: {e}"))?;
    send(&[key(VK_CONTROL, false), key(VK_C, false), key(VK_C, true), key(VK_CONTROL, true)])?;

    let deadline = Instant::now() + Duration::from_millis(700);
    let mut copied = None;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(30));
        if let Ok(t) = cb.get_text() {
            if !t.is_empty() {
                copied = Some(t.replace("\r\n", "\n"));
                break;
            }
        }
    }
    restore(&mut cb, saved);
    Ok(copied)
}

fn save(cb: &mut Clipboard) -> Saved {
    if let Ok(t) = cb.get_text() {
        Saved::Text(t)
    } else if let Ok(img) = cb.get_image() {
        Saved::Image(img.to_owned_img())
    } else {
        Saved::Nothing
    }
}

fn restore(cb: &mut Clipboard, saved: Saved) {
    let result = match saved {
        // The user's own text is already in their history and clipboard
        // manager; don't add it a second time.
        Saved::Text(t) => cb.set().exclude_from_monitoring().exclude_from_history().text(t),
        Saved::Image(img) => cb.set_image(img),
        Saved::Nothing => cb.clear(),
    };
    if let Err(e) = result {
        log::warn!("could not restore the clipboard: {e}");
    }
}

pub fn type_text(text: &str) -> Result<()> {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for c in text.replace("\r\n", "\n").chars() {
        if c == '\n' {
            inputs.push(key(VK_RETURN, false));
            inputs.push(key(VK_RETURN, true));
            continue;
        }
        let mut buf = [0u16; 2];
        for unit in c.encode_utf16(&mut buf) {
            inputs.push(unicode(*unit, false));
            inputs.push(unicode(*unit, true));
        }
    }
    // Send in small batches so slow apps keep up.
    for chunk in inputs.chunks(64) {
        send(chunk)?;
        std::thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}
