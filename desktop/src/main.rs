//! The player's side of splitsecpclive: sits in the tray and relays the game's
//! traffic from localhost to the server, so that the game needs no patch.

// No console window on Windows.
#![windows_subsystem = "windows"]

#[macro_use]
#[allow(unused_macros)]
#[path = "../../src/logging.rs"]
mod logging;

#[allow(dead_code)]
#[path = "../../src/crypto.rs"]
mod crypto;
#[path = "../../src/describe.rs"]
mod describe;
#[allow(dead_code)]
#[path = "../../src/prudp.rs"]
mod prudp;
#[path = "../../src/relay.rs"]
mod relay;
#[allow(dead_code)]
#[path = "../../src/rmc.rs"]
mod rmc;

mod install;
mod settings;
#[cfg_attr(unix, path = "tray_unix.rs")]
#[cfg_attr(windows, path = "tray_windows.rs")]
mod tray;

use std::io;
use std::net::{ToSocketAddrs, UdpSocket};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Where the game looks, on this machine.
const LISTEN: &str = "127.0.0.1:31120";
const RETRY: Duration = Duration::from_secs(10);
const PROBE: Duration = Duration::from_secs(30);

/// A copy of the game's own first packet (`prudp.rs`), which any server answers.
const SYN: [u8; 15] = [0x3f, 0x31, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x62];

fn is_transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::Interrupted
    )
}

/// What the tray shows.
pub type Status = Arc<Mutex<String>>;

fn answers(server: &str) -> bool {
    let probe = || -> io::Result<()> {
        let remote = server
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::other("no address"))?;
        let socket = UdpSocket::bind(if remote.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })?;
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.connect(remote)?;
        socket.send(&SYN)?;
        socket.recv(&mut [0; 64]).map(|_| ())
    };
    probe().is_ok()
}

/// Keeps the relay running, waiting out a network or server that is not there.
fn serve(server: String, status: Status) {
    let watched = (server.clone(), Arc::clone(&status));
    thread::spawn(move || loop {
        let (server, status) = &watched;
        let state = if answers(server) {
            "connected to"
        } else {
            "no answer from"
        };
        *status.lock().expect("status lock") = format!("{state} {server}");
        thread::sleep(PROBE);
    });
    thread::spawn(move || loop {
        if let Err(error) = relay::run(LISTEN, &server) {
            log_error!("Relay stopped: {error}");
            // Not something that waiting mends.
            if error.kind() == io::ErrorKind::AddrInUse {
                *status.lock().expect("status lock") =
                    "port 31120 is taken (already running?)".into();
                return;
            }
        }
        thread::sleep(RETRY);
    });
}

fn run() -> io::Result<()> {
    // Held for as long as the app runs, so that there is only one.
    let Some(_only) = settings::only_instance()? else {
        return Ok(());
    };
    settings::record_pid()?;
    logging::set_up(logging::Level::Info, Some(settings::log_file()?));
    // The first start puts the app where it can be found again.
    if settings::is_first_run() {
        if let Err(error) = install::install() {
            log_error!("Installing failed: {error}");
        }
    }
    let server = settings::server()?;
    log_info!("Starting; server {server}");
    let status: Status = Arc::new(Mutex::new(format!("connecting to {server}")));
    serve(server, Arc::clone(&status));
    tray::run(status)
}

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        None => run(),
        Some("--install") => install::install(),
        Some("--uninstall") => install::uninstall(),
        Some("--stop") => settings::stop_running(),
        Some(other) => Err(io::Error::other(format!("unknown option {other}"))),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log_error!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}
