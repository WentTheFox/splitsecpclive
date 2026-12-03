//! The tunnel for games patched with Back on Air: their race traffic, when they
//! cannot reach each other or the server keeps it to itself. A patched game gives itself a virtual address (10.254.x.y)
//! and sends what is meant for another such address here, when it has no direct
//! path.
//!
//! A port of `tools/online/rdvd/relay.py` from
//! <https://github.com/xenophobentx/back-on-air> (MIT, Copyright (c) 2026
//! xenophobentx), which documents the "SR" wire format. Nothing answers a
//! datagram that fails a check, and no answer is larger than its request.
//! Not tried with the patch yet.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::crypto;
use crate::limits::Buckets;

const MAGIC: &[u8] = b"SR\x02";
const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const SEND: u8 = 3;
const DELIVER: u8 = 4;
const PEER: u8 = 5;
const PEERINFO: u8 = 6;
const HELLO_LENGTH: usize = 48;
const PEER_LENGTH: usize = 52;
const HEADER: usize = 20;
const MAX_PAYLOAD: usize = 1400;
const MAX_REGISTRATIONS: usize = 1024;
const MAX_PER_ADDRESS: usize = 8;
const LIFETIME: Duration = Duration::from_secs(90);
/// How often the expired are cleared away, rather than on every datagram.
const SWEEP: Duration = Duration::from_secs(1);
/// A race goes on when a lobby connection drops.
const PAIR_LIFETIME: Duration = Duration::from_secs(1800);

pub type VirtualAddress = [u8; 4];

/// The virtual address named by an IP address, if it is one.
pub fn virtual_address(ip: &str) -> Option<VirtualAddress> {
    let octets = ip.parse::<Ipv4Addr>().ok()?.octets();
    (octets[..2] == [10, 254] && !matches!(octets[3], 0 | 255)).then_some(octets)
}

struct Registration {
    address: SocketAddr,
    key: [u8; 16],
    seen: Instant,
    lan: [u8; 6],
    /// Its endpoints are never told to others.
    private: bool,
}

pub struct Tunnel {
    /// Never say where a player is, so that no direct path is ever made.
    pub tunnel_only: bool,
    registrations: HashMap<VirtualAddress, Registration>,
    /// The virtual address registered from a real one.
    senders: HashMap<SocketAddr, VirtualAddress>,
    swept: Option<Instant>,
    pairs: HashMap<[VirtualAddress; 2], Instant>,
    secret: [u8; 16],
    hellos: Buckets<IpAddr>,
    packets: Buckets<VirtualAddress>,
    bytes: Buckets<VirtualAddress>,
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("any key length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

fn tag(key: &[u8], parts: &[&[u8]]) -> [u8; 8] {
    *hmac(key, parts).first_chunk().expect("32 bytes")
}

fn endpoint(address: SocketAddr) -> [u8; 6] {
    let mut out = [0; 6];
    if let IpAddr::V4(ip) = address.ip() {
        out[..4].copy_from_slice(&ip.octets());
    }
    out[4..].copy_from_slice(&address.port().to_be_bytes());
    out
}

impl Default for Tunnel {
    fn default() -> Self {
        Tunnel {
            tunnel_only: false,
            senders: HashMap::new(),
            swept: None,
            registrations: HashMap::new(),
            pairs: HashMap::new(),
            secret: crypto::random(),
            hellos: Buckets::new(0.5, 10.0),
            packets: Buckets::new(400.0, 400.0),
            bytes: Buckets::new(65536.0, 65536.0),
        }
    }
}

/// Whether the games behind two virtual addresses are in one lobby. Each is
/// given with the IP address it was heard from.
pub type Together<'a> = dyn Fn((VirtualAddress, IpAddr), (VirtualAddress, IpAddr)) -> bool + 'a;

impl Tunnel {
    /// Handles a datagram; returns what to send, if anything.
    pub fn datagram(
        &mut self,
        data: &[u8],
        from: SocketAddr,
        now: Instant,
        together: &Together,
    ) -> Option<(SocketAddr, Vec<u8>)> {
        self.sweep(now);
        match *data.strip_prefix(MAGIC)?.first()? {
            HELLO if data.len() == HELLO_LENGTH => self.hello(data, from, now),
            SEND if data.len() > HEADER && data.len() <= HEADER + MAX_PAYLOAD => {
                self.forward(data, from, now, together)
            }
            PEER if data.len() == PEER_LENGTH => self.peer(data, from, now, together),
            _ => None,
        }
    }

    pub fn registered(&self) -> usize {
        self.registrations.len()
    }

    fn sweep(&mut self, now: Instant) {
        if self
            .swept
            .is_some_and(|at| now.saturating_duration_since(at) < SWEEP)
        {
            return;
        }
        self.swept = Some(now);
        self.registrations
            .retain(|_, r| now.saturating_duration_since(r.seen) <= LIFETIME);
        let registrations = &self.registrations;
        self.senders
            .retain(|_, vip| registrations.contains_key(vip));
        self.pairs
            .retain(|_, at| now.saturating_duration_since(*at) <= PAIR_LIFETIME);
    }

    /// Claims, or keeps alive, a virtual address.
    fn hello(
        &mut self,
        data: &[u8],
        from: SocketAddr,
        now: Instant,
    ) -> Option<(SocketAddr, Vec<u8>)> {
        let nonce = &data[4..12];
        let claimed: VirtualAddress = data[12..16].try_into().ok()?;
        virtual_address(&Ipv4Addr::from(claimed).to_string())?;
        let proof = &data[22..30];
        let welcome = |status: u8, rest: &[u8]| {
            let mut out = [MAGIC, &[WELCOME], nonce, &claimed, &[status]].concat();
            out.extend_from_slice(rest);
            Some((from, out))
        };
        match self.registrations.get_mut(&claimed) {
            Some(r) if r.address != from => {
                // The same tunnel on a new port proves it has the key.
                if proof != tag(&r.key, &[&data[..22]]) {
                    return welcome(1, &[0; 22]);
                }
                self.senders.remove(&r.address);
                self.senders.insert(from, claimed);
                r.address = from;
            }
            Some(_) => {}
            None => {
                // A restarted game claims a new address.
                if let Some(old) = self.senders.remove(&from) {
                    self.registrations.remove(&old);
                }
                let there = self.registrations.values();
                let there = there.filter(|r| r.address.ip() == from.ip()).count();
                if !self.hellos.allow(&from.ip(), now)
                    || there >= MAX_PER_ADDRESS
                    || self.registrations.len() >= MAX_REGISTRATIONS
                {
                    return None;
                }
                self.pairs.retain(|pair, _| !pair.contains(&claimed));
                let registration = Registration {
                    address: from,
                    key: crypto::random(),
                    seen: now,
                    lan: [0; 6],
                    private: false,
                };
                self.registrations.insert(claimed, registration);
                self.senders.insert(from, claimed);
            }
        }
        let r = self.registrations.get_mut(&claimed)?;
        r.seen = now;
        r.private = data[30] & 1 != 0;
        // A claimed LAN address is passed on only if it is a private one.
        let lan: [u8; 6] = data[16..22].try_into().ok()?;
        let ip = Ipv4Addr::new(lan[0], lan[1], lan[2], lan[3]);
        let usable = ip.is_private() && lan[..2] != [10, 254] && !r.private;
        r.lan = if usable { lan } else { [0; 6] };
        let rest = [&r.key[..], &endpoint(from)].concat();
        welcome(0, &rest)
    }

    /// The virtual address and key of the sender, if the datagram is signed
    /// with it and `to` is someone they may reach.
    fn check(
        &mut self,
        data: &[u8],
        signed: &[&[u8]],
        from: SocketAddr,
        now: Instant,
        together: &Together,
    ) -> Option<(VirtualAddress, [u8; 16], VirtualAddress)> {
        let source = *self.senders.get(&from)?;
        let r = self
            .registrations
            .get_mut(&source)
            .filter(|r| r.address == from)?;
        if data[12..20] != tag(&r.key, signed) {
            return None;
        }
        r.seen = now;
        let key = r.key;
        let to: VirtualAddress = data[4..8].try_into().ok()?;
        let there = self
            .registrations
            .get(&to)
            .filter(|_| to != source)?
            .address;
        let mut pair = [source, to];
        pair.sort_unstable();
        // The lobbies are behind a lock, so a pair known a moment ago is not
        // asked about again for every datagram.
        let fresh = self
            .pairs
            .get(&pair)
            .is_some_and(|&at| now.saturating_duration_since(at) < SWEEP);
        if !fresh && together((source, from.ip()), (to, there.ip())) {
            self.pairs.insert(pair, now);
        }
        self.pairs.contains_key(&pair).then_some((source, key, to))
    }

    fn forward(
        &mut self,
        data: &[u8],
        from: SocketAddr,
        now: Instant,
        together: &Together,
    ) -> Option<(SocketAddr, Vec<u8>)> {
        let payload = &data[HEADER..];
        let signed = [&data[..12], payload];
        let (source, _, to) = self.check(data, &signed, from, now, together)?;
        if !self.packets.allow(&source, now)
            || !self.bytes.spend(&source, payload.len() as f64, now)
        {
            crate::metrics::dropped("reason=\"rate_limit\"");
            return None;
        }
        let receiver = self.registrations.get(&to)?;
        let head = [MAGIC, &[DELIVER], &source, &data[8..12]].concat();
        let mac = tag(&receiver.key, &[&head, payload]);
        Some((receiver.address, [&head[..], &mac, payload].concat()))
    }

    /// Where a co-player is, for a direct path.
    fn peer(
        &mut self,
        data: &[u8],
        from: SocketAddr,
        now: Instant,
        together: &Together,
    ) -> Option<(SocketAddr, Vec<u8>)> {
        let (source, key, to) = self.check(data, &[&data[..12]], from, now, together)?;
        let other = self.registrations.get(&to)?;
        if self.tunnel_only || other.private || !self.packets.allow(&source, now) {
            return None;
        }
        let mut pair = [source, to];
        pair.sort_unstable();
        let pair_key = hmac(&self.secret, &[b"P", &pair[0], &pair[1]]);
        let body = [
            MAGIC,
            &[PEERINFO],
            &to,
            &data[8..12],
            &endpoint(other.address),
            &other.lan,
            &pair_key[..16],
        ]
        .concat();
        let mac = tag(&key, &[&body]);
        Some((from, [&body[..], &mac].concat()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddrV4;

    fn hello(vip: u8) -> Vec<u8> {
        let mut out = [MAGIC, &[HELLO], &[7; 8], &[10, 254, 0, vip]].concat();
        out.resize(HELLO_LENGTH, 0);
        out
    }

    fn from(port: u16) -> SocketAddr {
        SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), port).into()
    }

    #[test]
    fn a_tunnel_only_tunnel_never_says_where_a_player_is() {
        for tunnel_only in [false, true] {
            let mut tunnel = Tunnel {
                tunnel_only,
                ..Tunnel::default()
            };
            let now = Instant::now();
            let together: &Together = &|_, _| true;
            let (_, welcome) = tunnel.datagram(&hello(1), from(1), now, together).unwrap();
            tunnel.datagram(&hello(2), from(2), now, together).unwrap();
            let head = [MAGIC, &[PEER], &[10, 254, 0, 2], &[0; 4]].concat();
            let mut ask = [&head[..], &tag(&welcome[17..33], &[&head])].concat();
            ask.resize(PEER_LENGTH, 0);
            let answer = tunnel.datagram(&ask, from(1), now, together);
            assert_eq!(answer.is_none(), tunnel_only);
        }
    }

    #[test]
    fn forwards_signed_datagrams_between_players_of_one_lobby() {
        let mut tunnel = Tunnel::default();
        let now = Instant::now();
        let apart: &Together = &|_, _| false;
        let together: &Together = &|_, _| true;
        let mut keys = Vec::new();
        for (port, vip) in [(1, 1), (2, 2)] {
            let (_, welcome) = tunnel
                .datagram(&hello(vip), from(port), now, apart)
                .unwrap();
            assert_eq!((welcome.len(), welcome[16]), (39, 0));
            keys.push(welcome[17..33].to_vec());
        }
        // Taken: no key is given out.
        let (_, refused) = tunnel.datagram(&hello(1), from(3), now, apart).unwrap();
        assert_eq!((refused[16], &refused[17..]), (1, &[0; 22][..]));

        let head = [MAGIC, &[SEND], &[10, 254, 0, 2], &[0x23, 0x8f, 0x23, 0x8f]].concat();
        let mac = tag(&keys[0], &[&head, b"race"]);
        let send = [&head[..], &mac, b"race"].concat();
        assert!(tunnel.datagram(&send, from(1), now, apart).is_none());
        let (to, delivered) = tunnel.datagram(&send, from(1), now, together).unwrap();
        assert_eq!((to, delivered.len()), (from(2), send.len()));
        assert_eq!(delivered[4..8], [10, 254, 0, 1]);
        assert_eq!(
            delivered[12..20],
            tag(&keys[1], &[&delivered[..12], b"race"])
        );
        // The pair is remembered once the lobby is gone.
        assert!(tunnel.datagram(&send, from(1), now, apart).is_some());
    }
}
