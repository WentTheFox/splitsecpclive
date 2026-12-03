//! The tray icon, over the StatusNotifierItem protocol.

use std::io;
use std::process::Command;
use std::thread;
use std::time::Duration;

use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::MenuItem;

use crate::{install, settings, Status};

struct App {
    status: String,
}

/// `assets/icon.svg` rendered to 64 by 64 pixels of RGBA; the protocol wants ARGB.
fn icon() -> ksni::Icon {
    let mut data = include_bytes!("../assets/icon-64.rgba").to_vec();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    ksni::Icon {
        width: 64,
        height: 64,
        data,
    }
}

fn open(path: io::Result<std::path::PathBuf>) {
    if let Err(error) = path.and_then(|path| Command::new("xdg-open").arg(path).spawn()) {
        log_error!("Opening a file failed: {error}");
    }
}

fn item(label: impl Into<String>, activate: fn(&mut App)) -> MenuItem<App> {
    StandardItem {
        label: label.into(),
        activate: Box::new(activate),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for App {
    fn id(&self) -> String {
        "splitsecpclive".into()
    }

    fn title(&self) -> String {
        format!("splitsecpclive: {}", self.status)
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![icon()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "splitsecpclive".into(),
            description: self.status.clone(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: self.status.clone(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            item("Open settings", |_| open(settings::path())),
            item("Open log", |_| open(settings::log_path())),
            CheckmarkItem {
                label: "Start with computer".into(),
                checked: install::starts_at_login(),
                activate: Box::new(|_: &mut Self| {
                    if let Err(error) = install::set_start_at_login(!install::starts_at_login()) {
                        log_error!("Changing the start at login failed: {error}");
                    }
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            item("Quit", |_| std::process::exit(0)),
        ]
    }
}

pub fn run(status: Status) -> io::Result<()> {
    let current = |status: &Status| status.lock().expect("status lock").clone();
    let app = App {
        status: current(&status),
    };
    // At login the tray may come up after us, and some desktops have none:
    // the relay runs either way.
    let handle = app.assume_sni_available(true).spawn();
    let handle = match handle {
        Ok(handle) => Some(handle),
        Err(error) => {
            log_warn!("No tray icon: {error}");
            None
        }
    };
    loop {
        thread::sleep(Duration::from_secs(2));
        if let Some(handle) = &handle {
            let status = current(&status);
            handle.update(|app| app.status = status);
        }
    }
}
