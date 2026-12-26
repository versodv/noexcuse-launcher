use tokio::sync::mpsc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

pub const APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/noexcuse.ico");

#[cfg(windows)]
pub const SHOW_WINDOW_EVENT_NAME: &str = "Local\\NoExcuseLauncher_Rust_ShowWindow\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Open,
    CheckUpdates,
    Exit,
}

pub fn decode_app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(APP_ICON_BYTES, image::ImageFormat::Ico).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((rgba.into_raw(), w, h))
}

/// Spawns a dedicated Windows thread hosting the native System Tray icon and Win32 message pump.
/// Returns a receiver that immediately yields `TrayCommand` on left-click or context menu selection.
pub fn spawn_tray_thread() -> mpsc::UnboundedReceiver<TrayCommand> {
    let (tx, rx) = mpsc::unbounded_channel::<TrayCommand>();

    #[cfg(windows)]
    {
        let tx_wake = tx.clone();
        std::thread::Builder::new()
            .name("ne-single-instance-wake".into())
            .spawn(move || {
                use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
                use windows_sys::Win32::System::Threading::{
                    CreateEventW, WaitForSingleObject, INFINITE,
                };

                let name: Vec<u16> = SHOW_WINDOW_EVENT_NAME.encode_utf16().collect();
                unsafe {
                    let ev = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
                    if ev.is_null() {
                        return;
                    }
                    loop {
                        let res = WaitForSingleObject(ev, INFINITE);
                        if res == WAIT_OBJECT_0 {
                            if tx_wake.send(TrayCommand::Open).is_err() {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    let _ = CloseHandle(ev);
                }
            })
            .ok();
    }

    std::thread::Builder::new()
        .name("ne-tray".into())
        .spawn(move || {
            let open_item = MenuItem::new("NoExcuse Launcher'ı Aç / Open", true, None);
            let check_item = MenuItem::new("Güncellemeleri Kontrol Et / Check Updates", true, None);
            let quit_item = MenuItem::new("Çıkış / Exit", true, None);

            let open_id = open_item.id().clone();
            let check_id = check_item.id().clone();
            let quit_id = quit_item.id().clone();

            let menu = Menu::new();
            let _ = menu.append(&open_item);
            let _ = menu.append(&check_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&quit_item);

            let icon = decode_app_icon_rgba()
                .and_then(|(rgba, w, h)| Icon::from_rgba(rgba, w, h).ok());

            let mut builder = TrayIconBuilder::new()
                .with_tooltip("NoExcuse Launcher")
                .with_menu(Box::new(menu));
            if let Some(ic) = icon {
                builder = builder.with_icon(ic);
            }

            let _tray = match builder.build() {
                Ok(t) => t,
                Err(_) => return,
            };

            let tx_menu = tx.clone();
            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                if ev.id == open_id {
                    let _ = tx_menu.send(TrayCommand::Open);
                } else if ev.id == check_id {
                    let _ = tx_menu.send(TrayCommand::CheckUpdates);
                } else if ev.id == quit_id {
                    let _ = tx_menu.send(TrayCommand::Exit);
                }
            }));

            let tx_click = tx.clone();
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                match ev {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let _ = tx_click.send(TrayCommand::Open);
                    }
                    _ => {}
                }
            }));

            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
                };
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        })
        .ok();

    rx
}
