//! The tray icon on Windows. The icon only works while its thread handles
//! window messages.

use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::null_mut;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, SetTimer, TranslateMessage, MSG,
};

use crate::{install, settings, Status};

const SIZE: u32 = 32;

/// A chequered flag, as RGBA.
fn icon() -> io::Result<Icon> {
    let data = (0..SIZE * SIZE)
        .flat_map(|i| {
            let light = (i % SIZE / 8 + i / SIZE / 8).is_multiple_of(2);
            let shade = if light { 0xf0 } else { 0x20 };
            [shade, shade, shade, 0xff]
        })
        .collect();
    Icon::from_rgba(data, SIZE, SIZE).map_err(io::Error::other)
}

fn open(path: io::Result<PathBuf>) {
    if let Err(error) = path.and_then(|path| Command::new("notepad").arg(path).spawn()) {
        log_error!("Opening a file failed: {error}");
    }
}

pub fn run(status: Status) -> io::Result<()> {
    let current = || status.lock().expect("status lock").clone();
    let mut shown = current();
    let state = MenuItem::new(&shown, false, None);
    let open_settings = MenuItem::new("Open settings", true, None);
    let open_log = MenuItem::new("Open log", true, None);
    let at_login = CheckMenuItem::new(
        "Start with computer",
        true,
        install::starts_at_login(),
        None,
    );
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &state,
        &PredefinedMenuItem::separator(),
        &open_settings,
        &open_log,
        &at_login,
        &PredefinedMenuItem::separator(),
        &quit,
    ])
    .map_err(io::Error::other)?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(format!("splitsecpclive: {shown}"))
        .with_icon(icon()?)
        .build()
        .map_err(io::Error::other)?;

    // Wakes the loop to look at the status when nothing else does.
    // SAFETY: a timer of this thread, with no window and no callback.
    unsafe { SetTimer(null_mut(), 0, 1000, None) };
    // SAFETY: MSG is plain data, for GetMessageW to fill.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: `message` is valid for the whole of each call.
        unsafe {
            if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                return Ok(());
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *open_settings.id() {
                open(settings::path());
            } else if event.id == *open_log.id() {
                open(settings::log_path());
            } else if event.id == *at_login.id() {
                // The tick has already flipped.
                if let Err(error) = install::set_start_at_login(at_login.is_checked()) {
                    log_error!("Changing the start at login failed: {error}");
                }
                at_login.set_checked(install::starts_at_login());
            } else if event.id == *quit.id() {
                // Returning drops the icon, so that none is left behind.
                return Ok(());
            }
        }
        let now = current();
        if now != shown {
            shown = now;
            state.set_text(&shown);
            if let Err(error) = tray.set_tooltip(Some(format!("splitsecpclive: {shown}"))) {
                log_warn!("Updating the tray failed: {error}");
            }
        }
    }
}
