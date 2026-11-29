//! The small floating status pill. It must never take keyboard focus away from
//! the app the user is dictating into.

use crate::state::AppState;
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

pub const LABEL: &str = "indicator";

#[derive(Debug, Clone, Serialize)]
pub struct IndicatorState {
    /// "listening" | "hands_free" | "processing" | "done" | "error"
    pub state: &'static str,
    pub message: String,
}

pub fn setup(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let _ = win.set_ignore_cursor_events(true);
    position(app);
    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32::make_non_activating(hwnd.0);
    }
}

/// Bottom-centre of the primary screen, just above the taskbar.
fn position(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let Ok(Some(monitor)) = win.primary_monitor() else { return };
    let area = monitor.work_area();
    let Ok(size) = win.outer_size() else { return };
    let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
    let margin = (24.0 * monitor.scale_factor()) as i32;
    let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

pub fn show(app: &AppHandle, state: &'static str, message: impl Into<String>) {
    let s = app.state::<AppState>();
    s.indicator_gen.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit_to(LABEL, "indicator-state", IndicatorState { state, message: message.into() });
    let Some(win) = app.get_webview_window(LABEL) else { return };
    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32::show_no_activate(hwnd.0);
        return;
    }
    let _ = win.show();
}

/// How long the pill takes to fade out. Must match the fade in Indicator.tsx.
const FADE: Duration = Duration::from_millis(300);

/// Show a final state, then fade out after `after` unless something newer happened.
pub fn show_then_hide(app: &AppHandle, state: &'static str, message: impl Into<String>, after: Duration) {
    show(app, state, message);
    let gen = app.state::<AppState>().indicator_gen.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let current = || app.state::<AppState>().indicator_gen.load(Ordering::SeqCst) == gen;
        std::thread::sleep(after);
        if !current() {
            return;
        }
        let _ = app.emit_to(LABEL, "indicator-fade", ());
        std::thread::sleep(FADE);
        if current() {
            hide(&app);
        }
    });
}

pub fn hide(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    // The pill is shown with a direct Win32 call (so it never takes focus), which
    // Tauri doesn't know about. Tauri's own hide() then thinks the window is
    // already hidden and does nothing, so hide it the same direct way.
    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32::hide(hwnd.0);
        return;
    }
    let _ = win.hide();
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    pub fn hide(raw: *mut c_void) {
        unsafe {
            let _ = ShowWindow(HWND(raw), SW_HIDE);
        }
    }

    pub fn make_non_activating(raw: *mut c_void) {
        let hwnd = HWND(raw);
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
        }
    }

    pub fn show_no_activate(raw: *mut c_void) {
        let hwnd = HWND(raw);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
