//! What app is the user dictating into? Used to switch on email formatting.

#[derive(Debug, Clone, Default)]
pub struct ForegroundApp {
    /// Executable name in lower case, e.g. "outlook.exe".
    pub process: String,
    pub title: String,
}

impl ForegroundApp {
    /// Desktop mail apps, or a browser tab whose title names a webmail service.
    pub fn is_email(&self) -> bool {
        const MAIL_APPS: [&str; 5] = ["outlook.exe", "olk.exe", "thunderbird.exe", "hxoutlook.exe", "mailspring.exe"];
        const BROWSERS: [&str; 7] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"];
        const WEBMAIL: [&str; 6] = ["gmail", "outlook", "yahoo mail", "proton mail", "fastmail", "icloud mail"];
        if MAIL_APPS.contains(&self.process.as_str()) {
            return true;
        }
        let title = self.title.to_lowercase();
        BROWSERS.contains(&self.process.as_str()) && WEBMAIL.iter().any(|w| title.contains(w))
    }
}

#[cfg(windows)]
pub fn foreground_app() -> ForegroundApp {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return ForegroundApp::default();
        }
        let mut title_buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut title_buf);
        let title = String::from_utf16_lossy(&title_buf[..n.max(0) as usize]);

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut process = String::new();
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                process = path.rsplit('\\').next().unwrap_or("").to_lowercase();
            }
            let _ = CloseHandle(handle);
        }
        ForegroundApp { process, title }
    }
}

#[cfg(not(windows))]
pub fn foreground_app() -> ForegroundApp {
    ForegroundApp::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_email_apps() {
        let app = |p: &str, t: &str| ForegroundApp { process: p.into(), title: t.into() };
        assert!(app("outlook.exe", "Inbox").is_email());
        assert!(app("chrome.exe", "Inbox (3) - someone@example.com - Gmail - Google Chrome").is_email());
        assert!(!app("chrome.exe", "YouTube - Google Chrome").is_email());
        assert!(!app("slack.exe", "general").is_email());
    }
}
