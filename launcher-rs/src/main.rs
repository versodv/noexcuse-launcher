#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod core;
mod gpu;
mod i18n;
mod icons;
mod theme;
mod tray;
mod ui;
mod widgets;

use app::LauncherApp;
use config::{AppPaths, AppSettings};
use iced::{window, Size};

#[cfg(windows)]
fn ensure_single_instance() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\NoExcuseLauncher_Rust_SingleInstance\0"
        .encode_utf16()
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

#[cfg(not(windows))]
fn ensure_single_instance() -> bool {
    true
}

#[cfg(windows)]
fn focus_existing_instance() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, SetForegroundWindow, ShowWindow, ASFW_ANY,
        SW_RESTORE, SW_SHOW,
    };

    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);

        // Preferred path: signal the running instance so it restores the window
        // through iced/winit (`window::change_mode(Mode::Windowed)`). Calling
        // Win32 `ShowWindow(SW_SHOW)` directly leaves winit's internal
        // `WindowFlags::VISIBLE` flag as `false`, which causes the next
        // `set_maximized` / `toggle_maximize` call to immediately hide the window.
        let ev_name: Vec<u16> = tray::SHOW_WINDOW_EVENT_NAME.encode_utf16().collect();
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
        if !ev.is_null() {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
            return;
        }

        // Fallback if an older instance without the named event is running.
        let titles = [
            format!("NoExcuse Launcher v{}\0", env!("CARGO_PKG_VERSION")),
            "NoExcuse Launcher\0".to_string(),
        ];
        for title in &titles {
            let wide: Vec<u16> = title.encode_utf16().collect();
            let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                break;
            }
        }
    }
}

#[cfg(not(windows))]
fn focus_existing_instance() {}

pub fn main() -> iced::Result {
    // Prefer hardware GPU over LowPower/WARP software fallback. On desktop Windows
    // systems with virtual display adapters (e.g., Sunshine/Apollo/SudoMaker),
    // iced_wgpu's default PowerPreference::LowPower can fall back to Microsoft WARP
    // (d3d10warp.dll), causing severe UI/animation stutter at 1440p/4K.
    if std::env::var_os("WGPU_POWER_PREFERENCE").is_none() {
        std::env::set_var("WGPU_POWER_PREFERENCE", "high");
    }

    if !ensure_single_instance() {
        focus_existing_instance();
        return Ok(());
    }

    let paths = AppPaths::resolve();
    let saved = AppSettings::load(&paths.settings_path);
    let (init_w, init_h) = saved.window_bounds.initial_size();
    let initial_size = Size::new(init_w, init_h);

    let win_icon = tray::decode_app_icon_rgba()
        .and_then(|(rgba, w, h)| window::icon::from_rgba(rgba, w, h).ok());

    iced::application(LauncherApp::title, LauncherApp::update, LauncherApp::view)
        .subscription(LauncherApp::subscription)
        .theme(LauncherApp::theme)
        .window(window::Settings {
            size: initial_size,
            min_size: Some(Size::new(920.0, 620.0)),
            icon: win_icon,
            decorations: false,
            exit_on_close_request: false,
            ..Default::default()
        })
        .run_with(LauncherApp::boot)
}
