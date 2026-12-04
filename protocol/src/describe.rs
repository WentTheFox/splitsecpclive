//! Plain words for what passes by, for the logs.

use crate::crypto::payload_cipher;
use crate::prudp::{
    Packet, FLAG_ACK, TYPE_CONNECT, TYPE_DATA, TYPE_DISCONNECT, TYPE_PING, TYPE_SYN,
};
use crate::rmc::Reader;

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

/// Calls whose parameters hold a password key: never logged, not even raw.
#[allow(dead_code)] // the desktop app shows no raw bytes
pub fn is_secret(protocol: u8, method: u32) -> bool {
    matches!((protocol, method), (0x19, 1 | 4))
}

/// Players' own text, quoted so that it cannot forge log lines, and cut short.
fn quoted(reader: &mut Reader) -> Option<String> {
    let text: String = reader.string()?.chars().take(64).collect();
    Some(format!("{text:?}"))
}

fn pids(reader: &mut Reader) -> Option<String> {
    let count = reader.u32()?.min(16);
    let all: Option<Vec<String>> = (0..count)
        .map(|_| reader.u32().map(|pid| pid.to_string()))
        .collect();
    Some(all?.join(", "))
}

/// A lobby as the game sends it: its type, a wrapper length, then the fields.
fn lobby(reader: &mut Reader) -> Option<String> {
    let kind = quoted(reader)?;
    reader.u32()?;
    let mut body = Reader(reader.buffer()?);
    let id = body.u32()?;
    body.bytes(8)?; // owner and host
    let (min, max) = (body.u16()?, body.u16()?);
    let mut settings = [0; 4];
    for setting in &mut settings {
        *setting = body.u32()?;
    }
    let [policy, argument, flags, state] = settings;
    let description = quoted(&mut body)?;
    // The type specific data follows: ten little-endian u32 attributes for a
    // game lobby. Attribute 0 is 1 for public and 2 for private; attribute 1
    // is the event (game mode) number. The rest is not understood yet.
    let attributes: Vec<u32> = std::iter::from_fn(|| body.u32()).collect();
    Some(format!(
        "lobby {id} {kind}, {min}-{max} players, policy {policy}/{argument}, flags {flags:#x}, state {state}, description {description}, attributes {attributes:?}"
    ))
}

/// What a call's parameters say. Never a password key or a player's address;
/// `None` if there is nothing to tell or they are not laid out as expected.
pub fn details(protocol: u8, method: u32, parameters: &[u8]) -> Option<String> {
    let r = &mut Reader(parameters);
    Some(match (protocol, method) {
        (0x0a, 1 | 2 | 4) | (0x19, 1) | (0x14, 2) => format!("name {}", quoted(r)?),
        (0x0a, 3) | (0x14, 1 | 3 | 7) | (0x19, 18) => format!("PID {}", r.u32()?),
        // The addresses themselves are left out.
        (0x0b, 1 | 4) | (0x03, 1 | 3) => format!("{} addresses", r.u32()?),
        (0x0b, 2 | 3) => {
            r.u32()?;
            format!("PID {}", r.u32()?)
        }
        (0x14, 10) => format!("relationship {}", r.u8()?),
        (0x15, 1 | 4) => lobby(r)?,
        (0x15, 2 | 9 | 12 | 16 | 21 | 26) => format!("lobby {}", r.u32()?),
        (0x15, 5) => {
            let id = r.u32()?;
            let guests = pids(r)?;
            format!("lobby {id}, to PID {guests}, message {}", quoted(r)?)
        }
        (0x15, 6 | 7 | 11) => {
            let id = r.u32()?;
            format!("lobby {id}, message {}", quoted(r)?)
        }
        (0x15, 8) => {
            let id = r.u32()?;
            format!("lobby {id}, for PID {}", pids(r)?)
        }
        (0x15, 17) => {
            let kind = quoted(r)?;
            format!("type {kind}, from {}, at most {}", r.u32()?, r.u32()?)
        }
        (0x15, 18) => format!("description {}", quoted(r)?),
        (0x15, 30) => format!("lobby {}, state {}", r.u32()?, r.u32()?),
        _ => return None,
    })
}

/// The words for a known call, followed by what it says.
pub fn line(protocol: u8, method: u32, parameters: &[u8]) -> Option<String> {
    let words = call(protocol, method)?;
    Some(match details(protocol, method, parameters) {
        Some(details) => format!("{words}: {details}"),
        None => words.into(),
    })
}

/// Asked several times a second while a menu is open.
pub fn is_poll(protocol: u8, method: u32) -> bool {
    matches!((protocol, method), (0x14, 10) | (0x15, 10))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    Known(String),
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
        TYPE_SYN => Some(Seen::Known("connecting".into())),
        TYPE_CONNECT => Some(Seen::Known("opening a connection".into())),
        TYPE_DISCONNECT => Some(Seen::Known("disconnecting".into())),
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
    Some(match line(protocol, method, message.get(13..)?) {
        Some(_) if is_poll(protocol, method) => Seen::Poll,
        Some(line) => Seen::Known(line),
        None => Seen::Unknown(format!("call {protocol:#04x}/{method}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rmc::Writer;

    #[test]
    fn names_what_the_game_sends() {
        let syn = crate::prudp::hex("3f3120000000000000000000000062");
        assert_eq!(datagram(&syn), Some(Seen::Known("connecting".into())));
        assert!(matches!(datagram(&[1, 2, 3]), Some(Seen::Unknown(_))));
        assert_eq!(call(0x14, 7), Some("removing a friend"));
        assert_eq!(call(0x65, 2), None);
    }

    #[test]
    fn tells_what_a_call_says_without_its_secrets() {
        let create = Writer::default().string("Ann\nx").string("0123abcd").0;
        assert_eq!(
            line(0x19, 1, &create).unwrap(),
            "creating an account: name \"Ann\\nx\""
        );
        assert_eq!(line(0x19, 4, &create).unwrap(), "changing the password");
        let register = Writer::default()
            .u32(1)
            .string("prudp:/address=203.0.113.7;port=9103")
            .0;
        assert!(!line(0x0b, 1, &register).unwrap().contains("203."));
        let invite = Writer::default().u32(3).u32(1).u32(1001).string("hi").0;
        assert_eq!(
            details(0x15, 5, &invite).unwrap(),
            "lobby 3, to PID 1001, message \"hi\""
        );
        assert_eq!(details(0x15, 5, &invite[..6]), None);
    }
}
