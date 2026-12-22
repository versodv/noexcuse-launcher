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
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let titles = [
        format!("NoExcuse Launcher v{}\0", env!("CARGO_PKG_VERSION")),
        "NoExcuse Launcher\0".to_string(),
    ];
    unsafe {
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
    if !ensure_single_instance() {
        focus_existing_instance();
        return Ok(());
    }

    let paths = AppPaths::resolve();
    let saved = AppSettings::load(&paths.settings_path);
    let initial_size = if saved.window_bounds.valid {
        Size::new(
            saved.window_bounds.w.clamp(920.0, 3840.0),
            saved.window_bounds.h.clamp(620.0, 2160.0),
        )
    } else {
        Size::new(1280.0, 820.0)
    };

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
