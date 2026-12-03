//! Puts the app in the user's own folders, with launchers and a start at login.
//! No administrator rights are needed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const NAME: &str = "splitsecpclive";

fn home(variable: &str) -> io::Result<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other(format!("{variable} is not set")))
}

/// Where the installed copy lives.
fn program() -> io::Result<PathBuf> {
    Ok(if cfg!(windows) {
        home("LOCALAPPDATA")?.join(NAME).join("splitsecpclive.exe")
    } else {
        home("HOME")?.join(".local/share/splitsecpclive/splitsecpclive")
    })
}

fn copy_program() -> io::Result<PathBuf> {
    let (from, to) = (std::env::current_exe()?, program()?);
    if from != to {
        fs::create_dir_all(to.parent().ok_or_else(|| io::Error::other("no folder"))?)?;
        // A running copy cannot be written over, but it can be moved aside.
        let _ = fs::rename(&to, to.with_extension("old"));
        fs::copy(from, &to)?;
    }
    Ok(to)
}

#[cfg(unix)]
fn desktop_entry(program: &Path) -> String {
    let program = program.display();
    format!(
        "[Desktop Entry]
Type=Application
Name=splitsecpclive
Comment=Play Split/Second online
Exec=\"{program}\"
Icon=splitsecpclive
Categories=Game;
Actions=stop;

[Desktop Action stop]
Name=Stop
Exec=\"{program}\" --stop
"
    )
}

#[cfg(unix)]
fn menu_entry() -> io::Result<PathBuf> {
    Ok(home("HOME")?.join(".local/share/applications/splitsecpclive.desktop"))
}

#[cfg(unix)]
fn icon_file() -> io::Result<PathBuf> {
    Ok(home("HOME")?.join(".local/share/icons/hicolor/scalable/apps/splitsecpclive.svg"))
}

#[cfg(unix)]
fn login_entry() -> io::Result<PathBuf> {
    Ok(home("HOME")?.join(".config/autostart/splitsecpclive.desktop"))
}

#[cfg(unix)]
fn write(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, contents)
}

#[cfg(unix)]
pub fn starts_at_login() -> bool {
    login_entry().is_ok_and(|path| path.exists())
}

#[cfg(unix)]
pub fn set_start_at_login(on: bool) -> io::Result<()> {
    if on {
        write(&login_entry()?, &desktop_entry(&program()?))
    } else {
        remove(&login_entry()?)
    }
}

#[cfg(unix)]
pub fn install() -> io::Result<()> {
    let program = copy_program()?;
    write(&icon_file()?, include_str!("../assets/icon.svg"))?;
    write(&menu_entry()?, &desktop_entry(&program))?;
    set_start_at_login(true)
}

#[cfg(unix)]
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Leaves the settings and log.
#[cfg(unix)]
pub fn uninstall() -> io::Result<()> {
    crate::settings::stop_running()?;
    remove(&login_entry()?)?;
    remove(&menu_entry()?)?;
    remove(&icon_file()?)?;
    remove(&program()?)
}

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
fn quietly(program: &str, args: &[&str]) -> io::Result<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|status| status.success())
}

#[cfg(windows)]
pub fn starts_at_login() -> bool {
    quietly("reg", &["query", RUN_KEY, "/v", NAME]).unwrap_or(false)
}

#[cfg(windows)]
pub fn set_start_at_login(on: bool) -> io::Result<()> {
    let program = format!("\"{}\"", program()?.display());
    if on {
        quietly("reg", &["add", RUN_KEY, "/v", NAME, "/d", &program, "/f"])?;
    } else if starts_at_login() {
        quietly("reg", &["delete", RUN_KEY, "/v", NAME, "/f"])?;
    }
    Ok(())
}

/// The Start menu and desktop shortcuts, made or removed by PowerShell.
#[cfg(windows)]
fn shortcuts(program: Option<&Path>) -> io::Result<()> {
    let action = match program {
        Some(program) => format!(
            "$s = $w.CreateShortcut($p); $s.TargetPath = '{}'; $s.Save()",
            program.display().to_string().replace('\'', "''")
        ),
        None => "Remove-Item -ErrorAction Ignore $p".into(),
    };
    let script = format!(
        "$w = New-Object -ComObject WScript.Shell; \
         foreach ($f in 'Programs', 'Desktop') {{ \
         $p = Join-Path ([Environment]::GetFolderPath($f)) '{NAME}.lnk'; {action} }}"
    );
    quietly("powershell", &["-NoProfile", "-Command", &script]).map(|_| ())
}

#[cfg(windows)]
pub fn install() -> io::Result<()> {
    let program = copy_program()?;
    shortcuts(Some(&program))?;
    set_start_at_login(true)
}

/// Leaves the settings, the log and the program file, which may be running.
#[cfg(windows)]
pub fn uninstall() -> io::Result<()> {
    set_start_at_login(false)?;
    shortcuts(None)?;
    crate::settings::stop_running()
}
