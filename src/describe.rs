//! Plain words for what passes by, for the logs.

use crate::crypto::payload_cipher;
use crate::prudp::{
    Packet, FLAG_ACK, TYPE_CONNECT, TYPE_DATA, TYPE_DISCONNECT, TYPE_PING, TYPE_SYN,
};

/// What a remote method call is for, if we know. Server-to-game calls are the
/// notifications (0x0e) and NAT probes (0x03/2).
pub fn call(protocol: u8, method: u32) -> Option<&'static str> {
    Some(match (protocol, method) {
        (0x03, 1 | 3) => "asking to reach another player",
        (0x03, 2) => "being asked to reach another player",
        (0x0a, 1 | 2) => "signing in",
        (0x0a, 3) => "getting a session ticket",
        (0x0a, 4) => "looking up a player",
        (0x0b, 1 | 4) => "registering the game's address",
        (0x0b, 2 | 3) => "asking for a player's address",
        (0x0e, 1) => "lobby change notice",
        (0x14, 1 | 2) => "adding a friend",
        (0x14, 3) => "accepting a friend",
        (0x14, 7) => "removing a friend",
        (0x14, 10) => "refreshing the friends list",
        (0x15, 1) => "creating a lobby",
        (0x15, 2) => "closing a lobby",
        (0x15, 4) => "updating a lobby",
        (0x15, 5) => "sending an invitation",
        (0x15, 6) => "accepting an invitation",
        (0x15, 7) => "declining an invitation",
        (0x15, 8) => "cancelling an invitation",
        (0x15, 9 | 10) => "checking invitations",
        (0x15, 11) => "joining a lobby",
        (0x15, 12) => "leaving a lobby",
        (0x15, 16) => "getting the other players' addresses",
        (0x15, 17 | 18 | 21) => "looking for lobbies",
        (0x15, 26) => "launching the session",
        (0x15, 30) => "changing the lobby's state",
        (0x19, 1) => "creating an account",
        (0x19, 4) => "changing the password",
        (0x19, 18) => "checking whether a player is online",
        _ => return None,
    })
}

/// Asked several times a second while a menu is open.
pub fn is_poll(protocol: u8, method: u32) -> bool {
    matches!((protocol, method), (0x14, 10) | (0x15, 10))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    Known(&'static str),
    /// A known poll, too frequent to report.
    Poll,
    Unknown(String),
}

/// What a datagram says. `None` for what says nothing by itself:
/// acknowledgements, pings, answers and the later parts of long messages.
pub fn datagram(data: &[u8]) -> Option<Seen> {
    let packet = match Packet::parse(data) {
        Ok(packet) => packet,
        Err(error) => return Some(Seen::Unknown(format!("unreadable packet: {error:?}"))),
    };
    if packet.flags & FLAG_ACK != 0 {
        return None;
    }
    match packet.kind {
        TYPE_SYN => Some(Seen::Known("connecting")),
        TYPE_CONNECT => Some(Seen::Known("opening a connection")),
        TYPE_DISCONNECT => Some(Seen::Known("disconnecting")),
        TYPE_PING => None,
        TYPE_DATA => request(&packet.body),
        kind => Some(Seen::Unknown(format!("packet of type {kind}"))),
    }
}

fn request(body: &[u8]) -> Option<Seen> {
    let payload = payload_cipher(body.get(1..)?);
    let (&compression, data) = payload.split_first()?;
    let message = match compression {
        0 => data.to_vec(),
        _ => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, 65536).ok()?,
    };
    // Size, protocol with the high bit set for a request, call ID, method.
    let size = u32::from_le_bytes(*message.first_chunk()?);
    let &protocol = message.get(4)?;
    if size as usize != message.len() - 4 || protocol & 0x80 == 0 {
        return None;
    }
    let method = u32::from_le_bytes(*message.get(9..)?.first_chunk()?);
    let protocol = protocol & 0x7f;
    Some(match call(protocol, method) {
        Some(_) if is_poll(protocol, method) => Seen::Poll,
        Some(words) => Seen::Known(words),
        None => Seen::Unknown(format!("call {protocol:#04x}/{method}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_what_the_game_sends() {
        let syn = crate::prudp::tests::hex("3f3120000000000000000000000062");
        assert_eq!(datagram(&syn), Some(Seen::Known("connecting")));
        assert!(matches!(datagram(&[1, 2, 3]), Some(Seen::Unknown(_))));
        assert_eq!(call(0x14, 7), Some("removing a friend"));
        assert_eq!(call(0x65, 2), None);
    }
}
