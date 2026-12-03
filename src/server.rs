use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{SocketAddr, UdpSocket};

use crate::prudp::{Packet, FLAG_ACK, FLAG_NEED_ACK, TYPE_CONNECT, TYPE_SYN};
use crate::{hex, is_transient};

/// Builds the reply to a packet, if we know one.
///
/// `connection_signature` is what the client must sign its CONNECT with.
fn respond(request: &Packet, connection_signature: [u8; 4]) -> Option<Packet> {
    if request.flags & FLAG_NEED_ACK == 0 {
        return None;
    }
    let reply = Packet {
        source: request.destination,
        destination: request.source,
        kind: request.kind,
        flags: FLAG_ACK,
        session: request.session,
        signature: [0; 4],
        sequence: request.sequence,
        body: Vec::new(),
    };
    match request.kind {
        TYPE_SYN => Some(Packet {
            body: connection_signature.to_vec(),
            ..reply
        }),
        TYPE_CONNECT => Some(Packet {
            // The client's own connection signature signs what we send to it.
            signature: request.body.get(..4)?.try_into().ok()?,
            body: vec![0; 4],
            ..reply
        }),
        _ => None,
    }
}

/// A per-address signature, so that no per-client state is needed yet.
fn signature_for(keys: &RandomState, peer: SocketAddr) -> [u8; 4] {
    let mut hasher = keys.build_hasher();
    hasher.write(peer.to_string().as_bytes());
    (hasher.finish() as u32).to_le_bytes()
}

pub fn run(listen: &str) -> io::Result<()> {
    let socket = UdpSocket::bind(listen)?;
    println!("LSTN {}", socket.local_addr()?);

    let keys = RandomState::new();
    let mut buffer = [0; 65535];
    loop {
        let (length, peer) = match socket.recv_from(&mut buffer) {
            Ok(received) => received,
            Err(error) if is_transient(&error) => continue,
            Err(error) => return Err(error),
        };
        let data = &buffer[..length];
        println!("RECV <<< {peer} {} ({length} bytes)", hex(data));

        let request = match Packet::parse(data) {
            Ok(packet) => packet,
            Err(error) => {
                println!("DROP {error:?}");
                continue;
            }
        };
        let Some(response) = respond(&request, signature_for(&keys, peer)) else {
            println!("TODO no reply for {request:?}");
            continue;
        };
        let response = response.encode();
        match socket.send_to(&response, peer) {
            Ok(_) => println!("SEND >>> {peer} {}", hex(&response)),
            Err(error) => eprintln!("Send to {peer} failed: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(kind: u8, flags: u8, body: &[u8]) -> Packet {
        Packet {
            source: 0x3f,
            destination: 0x31,
            kind,
            flags,
            session: 0x0d,
            signature: [0; 4],
            sequence: 1,
            body: body.to_vec(),
        }
    }

    #[test]
    fn syn_gets_a_connection_signature() {
        let reply = respond(&packet(TYPE_SYN, FLAG_NEED_ACK, &[0; 4]), [1, 2, 3, 4]).unwrap();
        assert_eq!((reply.source, reply.destination), (0x31, 0x3f));
        assert_eq!((reply.kind, reply.flags), (TYPE_SYN, FLAG_ACK));
        assert_eq!(reply.body, [1, 2, 3, 4]);
    }

    #[test]
    fn connect_is_signed_with_the_client_signature() {
        let reply = respond(&packet(TYPE_CONNECT, FLAG_NEED_ACK, &[5, 6, 7, 8]), [0; 4]).unwrap();
        assert_eq!((reply.kind, reply.flags), (TYPE_CONNECT, FLAG_ACK));
        assert_eq!(reply.signature, [5, 6, 7, 8]);
    }

    #[test]
    fn ignores_acks_and_truncated_connects() {
        assert_eq!(respond(&packet(TYPE_SYN, FLAG_ACK, &[0; 4]), [0; 4]), None);
        assert_eq!(
            respond(&packet(TYPE_CONNECT, FLAG_NEED_ACK, &[]), [0; 4]),
            None
        );
    }
}
