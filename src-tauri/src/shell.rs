// explorer.exe mishandles URLs with real query strings (e.g. ely.by's OAuth URL) — open() doesn't
// https-only since `target` is backend-controlled data — blocks UNC paths/dangerous URI schemes
#[tauri::command]
pub fn open_external(target: String) -> Result<(), String> {
    if !target.starts_with("https://") {
        return Err("Разрешено открывать только https-ссылки".to_string());
    }
    open::that(target).map_err(|err| err.to_string())
}

// For local paths the launcher constructed itself (e.g. the game folder) — never fed
// attacker/backend-controlled input, so the http(s)-only restriction above doesn't apply
pub fn open_local_path(path: String) -> Result<(), String> {
    open::that(path).map_err(|err| err.to_string())
}

/// Where the main window may navigate (the page of the app and our own site, which the map page frames):
/// anything else, a link or a page of a frame sending the window away, is refused
pub fn navigation_allowed(url: &tauri::Url) -> bool {
    match url.scheme() {
        "tauri" | "about" | "blob" | "data" | "asset" | "ipc" => true,
        "http" | "https" => url.host_str().is_some_and(|host| {
            matches!(host, "tauri.localhost" | "ipc.localhost" | "asset.localhost" | "localhost" | "127.0.0.1")
                || host == "lemicraft.ru"
                || host.ends_with(".lemicraft.ru")
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::navigation_allowed;

    fn allowed(url: &str) -> bool {
        navigation_allowed(&tauri::Url::parse(url).unwrap())
    }

    #[test]
    fn the_app_and_our_own_site_are_allowed() {
        for url in [
            "http://tauri.localhost/",
            "https://tauri.localhost/index.html",
            "tauri://localhost/",
            "http://127.0.0.1:5173/",
            "http://localhost:5173/",
            "https://lemicraft.ru/map?embed=1",
            "https://map.lemicraft.ru/",
            "about:blank",
        ] {
            assert!(allowed(url), "{url}");
        }
    }

    #[test]
    fn other_sites_and_lookalikes_are_refused() {
        for url in [
            "https://evil.example/",
            "https://lemicraft.ru.evil.example/",
            "https://notlemicraft.ru/",
            "https://lemicraft.ru@evil.example/",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}

/// A rectangle of the screen in physical pixels
#[derive(serde::Deserialize)]
pub struct ScreenRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// The map holds the mouse (3D camera): the cursor is hidden and kept inside the map, in its middle to start with, while
/// the camera is turned by the movement of the mouse itself. Released when the map lets go or the window loses the focus.
/// The window lost the focus or is closing: the cursor must not stay clipped and hidden, whatever the page did
pub fn release_cursor(app: &tauri::AppHandle) {
    hold_cursor(app.clone(), false, None);
}

#[tauri::command]
pub fn hold_cursor(app: tauri::AppHandle, hold: bool, rect: Option<ScreenRect>) {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else { return };
    let _ = window.set_cursor_visible(!hold);
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{ClipCursor, SetCursorPos};
        // SAFETY: the rectangle lives through the call, and None lets the cursor go
        unsafe {
            match (hold, rect) {
                (true, Some(r)) if r.right > r.left && r.bottom > r.top => {
                    let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                    let area = RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
                    let _ = ClipCursor(Some(&area));
                }
                (true, _) => {
                    let _ = window.set_cursor_grab(true);
                }
                (false, _) => {
                    let _ = ClipCursor(None);
                    let _ = window.set_cursor_grab(false);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = rect;
        let _ = window.set_cursor_grab(hold);
    }
}
