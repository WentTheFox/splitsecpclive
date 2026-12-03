//! Asks another game server, such as Back on Air's, whether a password belongs
//! to an account there. It speaks as much of the game's protocol (the root
//! crate's `src/prudp.rs`, `src/crypto.rs` and `src/rmc.rs`) as one `Login`.
//!
//! `Login` carries only the name. The answer holds a ticket that opens with the
//! account's key, so the password never leaves us. Nothing is signed in to.
//!
//! Tried against this project's own server only.

use std::io;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use md5::Md5;

use crate::game;

/// The whole exchange. Nothing is sent again: the user can ask once more.
const DEADLINE: Duration = Duration::from_secs(5);

/// Our port and the authentication server's, as the game numbers them.
const US: u8 = 0x3f;
const THEM: u8 = 0x31;
const SYN: u8 = 0;
const CONNECT: u8 = 1;
const DATA: u8 = 2;
const DISCONNECT: u8 = 3;
const ACK: u8 = 0x1;
const RELIABLE_NEED_ACK: u8 = 0x2 | 0x4;

/// The environment variable naming that server, as host:port.
pub fn server() -> Option<String> {
    std::env::var("BACK_ON_AIR_SERVER")
        .ok()
        .filter(|server| !server.is_empty())
}

fn checksum(data: &[u8]) -> u8 {
    let (words, rest) = data.as_chunks::<4>();
    let sum = words
        .iter()
        .fold(0u32, |sum, &word| sum.wrapping_add(u32::from_le_bytes(word)));
    rest.iter()
        .chain(sum.to_le_bytes().iter())
        .fold(0xd2, |total, &byte| total.wrapping_add(byte))
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|&byte| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[usize::from(i)]);
            s.swap(usize::from(i), usize::from(j));
            byte ^ s[usize::from(s[usize::from(i)].wrapping_add(s[usize::from(j)]))]
        })
        .collect()
}

/// Whether `sealed`, data followed by its HMAC, was made with `key`.
fn opens(key: &[u8], sealed: &[u8]) -> bool {
    let Some((data, tag)) = sealed.len().checked_sub(16).and_then(|at| sealed.split_at_checked(at)) else {
        return false;
    };
    let mut mac = Hmac::<Md5>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(data);
    mac.verify_slice(tag).is_ok()
}

fn packet(kind: u8, flags: u8, session: u8, signature: [u8; 4], sequence: u16, body: &[u8]) -> Vec<u8> {
    let mut out = vec![US, THEM, kind | (flags << 3), session];
    out.extend_from_slice(&signature);
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(body);
    out.push(checksum(&out));
    out
}

struct Received {
    kind: u8,
    flags: u8,
    sequence: u16,
    body: Vec<u8>,
}

fn receive(socket: &UdpSocket, deadline: Instant) -> io::Result<Received> {
    let mut buffer = [0; 2048];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        socket.set_read_timeout(Some(left))?;
        let length = socket.recv(&mut buffer)?;
        let data = &buffer[..length];
        if length < 11 || checksum(&data[..length - 1]) != data[length - 1] {
            continue;
        }
        return Ok(Received {
            kind: data[2] & 0x7,
            flags: data[2] >> 3,
            sequence: u16::from_le_bytes([data[8], data[9]]),
            body: data[10..length - 1].to_vec(),
        });
    }
}

fn answer(socket: &UdpSocket, kind: u8, deadline: Instant) -> io::Result<Received> {
    loop {
        let received = receive(socket, deadline)?;
        if received.kind == kind && received.flags & ACK != 0 {
            return Ok(received);
        }
    }
}

fn take<'a>(data: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (head, tail) = data.split_at_checked(length)?;
    *data = tail;
    Some(head)
}

fn number(data: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(data, 4)?.try_into().ok()?))
}

/// The account's PID and ticket, if the answer to `Login` holds them.
fn ticket(message: &[u8]) -> Option<(u32, Vec<u8>)> {
    let mut data = message;
    let _length = number(&mut data)?;
    // Protocol, success, call, method.
    let head = take(&mut data, 10)?;
    if head[1] != 1 {
        return None;
    }
    let _result = number(&mut data)?;
    let pid = number(&mut data)?;
    let length = number(&mut data)?.try_into().ok()?;
    Some((pid, take(&mut data, length)?.to_vec()))
}

/// Whether `password` is that of the account called `name` on `server`. Blocks.
pub fn knows(server: &str, name: &str, password: &str) -> io::Result<bool> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(server)?;
    let deadline = Instant::now() + DEADLINE;
    let mut random = [0; 5];
    getrandom::fill(&mut random).expect("the OS random generator failed");
    let (session, ours) = (random[0], [random[1], random[2], random[3], random[4]]);

    socket.send(&packet(SYN, 0x4, 0, [0; 4], 0, &[0; 4]))?;
    let signature: [u8; 4] = answer(&socket, SYN, deadline)?
        .body
        .get(..4)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(io::ErrorKind::InvalidData)?;
    socket.send(&packet(CONNECT, RELIABLE_NEED_ACK, session, signature, 1, &ours))?;
    answer(&socket, CONNECT, deadline)?;

    // Login(name): protocol 0x0a, method 1.
    let mut call = vec![0x8a];
    call.extend_from_slice(&1u32.to_le_bytes());
    call.extend_from_slice(&1u32.to_le_bytes());
    call.extend_from_slice(&(name.len() as u16 + 1).to_le_bytes());
    call.extend_from_slice(name.as_bytes());
    call.push(0);
    // Uncompressed.
    let mut message = vec![0];
    message.extend_from_slice(&(call.len() as u32).to_le_bytes());
    message.extend_from_slice(&call);
    // The only fragment.
    let mut body = vec![0];
    body.extend(rc4(b"CD&ML", &message));
    socket.send(&packet(DATA, RELIABLE_NEED_ACK, session, signature, 2, &body))?;

    let mut reply = Vec::new();
    let mut expected = None;
    loop {
        let received = receive(&socket, deadline)?;
        if received.kind != DATA || received.flags & ACK != 0 {
            continue;
        }
        socket.send(&packet(DATA, ACK, session, signature, received.sequence, &[]))?;
        // Resent ones are only acknowledged again.
        if expected.is_some_and(|expected| received.sequence != expected) {
            continue;
        }
        expected = Some(received.sequence.wrapping_add(1));
        let Some((&fragment, payload)) = received.body.split_first() else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        match rc4(b"CD&ML", payload).split_first() {
            Some((0, data)) => reply.extend_from_slice(data),
            Some((_, data)) => reply.extend(
                miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, 64 * 1024)
                    .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?,
            ),
            None => return Err(io::ErrorKind::InvalidData.into()),
        }
        if fragment == 0 {
            break;
        }
        if reply.len() > 64 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    socket.send(&packet(DISCONNECT, RELIABLE_NEED_ACK, session, signature, 3, &[]))?;

    Ok(ticket(&reply).is_some_and(|(pid, sealed)| pid != 0 && opens(&game::derive_key(password, pid), &sealed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A packet the game sent.
    #[test]
    fn packets_match_the_games() {
        let capture = [0x3f, 0x31, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x62];
        assert_eq!(packet(SYN, 0x4, 0, [0; 4], 0, &[0; 4]), capture);
    }

    /// Needs a game server holding the account `Tester-ABC` with the password
    /// below, and `BACK_ON_AIR_SERVER` naming it.
    #[test]
    #[ignore = "needs a running game server"]
    fn asks_a_running_server() {
        let server = server().expect("BACK_ON_AIR_SERVER");
        let password = "abcdefghijkmnpqrstuvwxyz";
        assert!(knows(&server, "Tester-ABC", password).unwrap());
        assert!(!knows(&server, "Tester-ABC", "zzzzzzzzzzzzzzzzzzzzzzzz").unwrap());
        assert!(!knows(&server, "Nobody-ABC", password).unwrap());
    }
}
