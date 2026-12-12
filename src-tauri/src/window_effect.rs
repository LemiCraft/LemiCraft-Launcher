use tauri::AppHandle;

// Windows 11 only: Mica is smooth from 22000, acrylic lags on window drag/resize until 22H2 (22621)
#[cfg(windows)]
const MICA_MIN_BUILD: u32 = 22000;
#[cfg(windows)]
const ACRYLIC_MIN_BUILD: u32 = 22621;
// Matches the page's colour fade, so the backdrop outlives it instead of cutting out mid-transition
#[cfg(windows)]
const FADE_OUT_MS: u64 = 350;

#[cfg(windows)]
fn windows_build() -> u32 {
    sysinfo::System::kernel_version().and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

#[cfg(windows)]
pub fn is_supported() -> bool {
    windows_build() >= MICA_MIN_BUILD
}

#[cfg(target_os = "macos")]
pub fn is_supported() -> bool {
    true
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_supported() -> bool {
    false
}

#[tauri::command]
pub fn get_translucency_support() -> bool {
    is_supported()
}

#[derive(serde::Serialize)]
pub struct MaterialOption {
    id: &'static str,
    label: &'static str,
}

/// The backdrops this system can show (the page adds "off"): older Windows 11 builds have only Mica, the rest needs 22H2
#[tauri::command]
pub fn get_window_materials() -> Vec<MaterialOption> {
    #[cfg(windows)]
    {
        let build = windows_build();
        if build >= ACRYLIC_MIN_BUILD {
            return vec![
                MaterialOption { id: "mica", label: "Mica" },
                MaterialOption { id: "mica_alt", label: "Mica Alt" },
                MaterialOption { id: "acrylic", label: "Акрил" },
                MaterialOption { id: "acrylic_thin", label: "Акрил (тонкий)" },
            ];
        }
        if build >= MICA_MIN_BUILD {
            return vec![MaterialOption { id: "mica", label: "Mica" }];
        }
    }
    #[cfg(target_os = "macos")]
    {
        return vec![MaterialOption { id: "blur", label: "Размытие" }];
    }
    #[allow(unreachable_code)]
    Vec::new()
}

/// Applies a backdrop right away, without waiting for the settings to be saved
#[tauri::command]
pub fn apply_window_effect(app: AppHandle, enabled: bool, material: String) {
    apply(&app, enabled, &material);
}

/// The system backdrop of Windows 11 22H2 (the DWM one, as Mica is): 1 none, 3 the thin acrylic of transient windows
#[cfg(windows)]
fn set_dwm_backdrop(window: &tauri::WebviewWindow, kind: i32) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    let Ok(hwnd) = window.hwnd() else { return false };
    let dark: i32 = 1;
    // SAFETY: both values are i32 and the size passed is that of an i32
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), &dark as *const i32 as *const _, 4);
        DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(38), &kind as *const i32 as *const _, 4).is_ok()
    }
}

/// What to paint for a material on this build; an unknown or unsupported one falls back to the automatic choice
#[cfg(windows)]
fn pick_effect(material: &str, build: u32) -> (tauri::window::Effect, Option<tauri::window::Color>) {
    use tauri::window::{Color, Effect};
    let new_enough = build >= ACRYLIC_MIN_BUILD;
    match material {
        "mica" => (Effect::MicaDark, None),
        "mica_alt" if new_enough => (Effect::TabbedDark, None),
        "acrylic" if new_enough => (Effect::Acrylic, Some(Color(18, 17, 22, 160))),
        "acrylic_thin" if new_enough => (Effect::Acrylic, Some(Color(18, 17, 22, 90))),
        _ if new_enough => (Effect::Acrylic, Some(Color(18, 17, 22, 160))),
        _ => (Effect::MicaDark, None),
    }
}

// Backdrop on, or off again — the window itself stays transparent so this can flip at runtime
#[cfg(windows)]
pub fn apply(app: &AppHandle, enabled: bool, material: &str) {
    use std::sync::Mutex;
    use tauri::window::{Color, EffectsBuilder};
    use tauri::Manager;

    // save_settings runs on every setting change; re-applying an unchanged backdrop would flicker it
    static LAST: Mutex<Option<(bool, String)>> = Mutex::new(None);

    let Some(window) = app.get_webview_window("main") else { return };
    if !is_supported() {
        return;
    }
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let now = (enabled, material.to_string());
        if last.as_ref() == Some(&now) {
            return;
        }
        *last = Some(now);
    }

    if enabled {
        let build = windows_build();
        // the thin acrylic is the system's own, so it is not the same backdrop as the usual acrylic with a lighter tint
        let thin = material == "acrylic_thin" && build >= ACRYLIC_MIN_BUILD;
        let _ = window.set_effects(None);
        if thin && set_dwm_backdrop(&window, 3) {
            let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
            return;
        }
        let _ = set_dwm_backdrop(&window, 1);
        let (effect, color) = pick_effect(material, build);
        let mut builder = EffectsBuilder::new().effect(effect);
        if let Some(color) = color {
            builder = builder.color(color);
        }
        let _ = window.set_effects(builder.build());
        let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
    } else {
        // Dropped only after the page has faded to opaque, and only if it wasn't switched back on meanwhile
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(FADE_OUT_MS));
            // The lock is let go before the window is touched: those calls wait for the main thread, which may be
            // waiting for this lock in apply() (a command runs there), and the two would wait for each other
            let still_off = {
                let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
                last.as_ref().is_some_and(|(on, _)| !on)
            };
            if still_off {
                let _ = window.set_effects(None);
                let _ = set_dwm_backdrop(&window, 1);
                let _ = window.set_background_color(Some(Color(20, 19, 23, 255)));
            }
        });
    }
}

#[cfg(target_os = "macos")]
pub fn apply(app: &AppHandle, enabled: bool, _material: &str) {
    use std::sync::Mutex;
    use tauri::window::{Color, Effect, EffectsBuilder};
    use tauri::Manager;

    static LAST: Mutex<Option<bool>> = Mutex::new(None);

    let Some(window) = app.get_webview_window("main") else { return };
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(enabled) {
            return;
        }
        *last = Some(enabled);
    }

    if enabled {
        let effects = EffectsBuilder::new()
            .effect(Effect::HudWindow)
            .radius(16.0)
            .state(tauri::window::EffectState::Active)
            .build();
        let _ = window.set_effects(effects);
        let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
    } else {
        let _ = window.set_effects(None);
        let _ = window.set_background_color(Some(Color(20, 19, 23, 255)));
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn apply(_app: &AppHandle, _enabled: bool, _material: &str) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use tauri::window::Effect;

    #[test]
    fn a_material_the_build_cannot_show_falls_back() {
        // Windows 11 before 22H2 has only Mica
        for material in ["auto", "mica_alt", "acrylic", "acrylic_thin", "nonsense"] {
            assert!(matches!(pick_effect(material, MICA_MIN_BUILD).0, Effect::MicaDark), "{material}");
        }
        assert!(matches!(pick_effect("mica", ACRYLIC_MIN_BUILD).0, Effect::MicaDark));
    }

    #[test]
    fn each_material_picks_its_own_backdrop_on_a_new_build() {
        assert!(matches!(pick_effect("mica_alt", ACRYLIC_MIN_BUILD).0, Effect::TabbedDark));
        assert!(matches!(pick_effect("acrylic", ACRYLIC_MIN_BUILD).0, Effect::Acrylic));
        assert!(matches!(pick_effect("auto", ACRYLIC_MIN_BUILD).0, Effect::Acrylic));
        // the thin acrylic is the lighter tint of the same backdrop
        let thin = pick_effect("acrylic_thin", ACRYLIC_MIN_BUILD).1.unwrap();
        let usual = pick_effect("acrylic", ACRYLIC_MIN_BUILD).1.unwrap();
        assert!(thin.3 < usual.3);
    }
}
