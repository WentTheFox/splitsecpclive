mod prudp;
mod relay;
mod server;

use std::io;
use std::process::ExitCode;

const DEFAULT_PORT: u16 = 31120;

const USAGE: &str = "Usage:
  splitsecpclive server [listen]          default: 0.0.0.0:31120
  splitsecpclive relay <remote> [listen]  default: 127.0.0.1:31120

Addresses are host:port.";

/// UDP sockets report ICMP errors from earlier sends on receive (notably on
/// Windows), which must not take the whole process down.
fn is_transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::Interrupted
    )
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["server"] => server::run(&format!("0.0.0.0:{DEFAULT_PORT}")),
        ["server", listen] => server::run(listen),
        ["relay", remote] => relay::run(&format!("127.0.0.1:{DEFAULT_PORT}"), remote),
        ["relay", remote, listen] => relay::run(listen, remote),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}
