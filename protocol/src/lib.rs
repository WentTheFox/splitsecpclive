//! The parts of splitsecpclive that both the game server and the tray app use:
//! the game's packet format, remote calls, cryptography, the relay, the packet
//! descriptions and the logging macros.
//!
//! The tray app takes this crate from a git tag; the server uses it by path.

#[macro_use]
pub mod logging;

pub mod crypto;
pub mod describe;
pub mod prudp;
pub mod relay;
pub mod rmc;

use std::io;

/// UDP sockets report ICMP errors from earlier sends on receive (notably on
/// Windows), which must not take the whole process down.
pub fn is_transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::Interrupted
    )
}
