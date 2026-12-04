//! Carries the traffic between two players, which they otherwise send each
//! other directly. For unmodified games; off by default.
//!
//! For each player looking at another there is one port: what the viewer sends
//! there is forwarded to the target, from the port on which the target knows the
//! viewer. Verified on a LAN only.
//!
//! Nothing is sent anywhere a player merely claims to be. A player is the IP
//! address of their signed-in connection to the secure server, which took a
//! ticket and a handshake to set up: only packets from it are taken, and only it
//! is sent to.
//!
//! What passes is watched (`raceprotocol.rs`), and forwarded as it is.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::is_transient;
use crate::limits::Buckets;
use crate::metrics;
use crate::raceprotocol::{Anomaly, Event, Inspector};
use crate::rmc::{Reader, Writer};

/// Ports from the first one up (31200 to 32767, the top of the default
/// Kubernetes nodePort range). A full lobby of eight takes 56, so this holds
/// 28 such lobbies or 784 one-against-one tunnels at once.
const MAX_PORTS: u16 = 1568;
/// So that one player cannot take them all.
const MAX_PORTS_EACH: usize = 32;
/// Per port and second, as the tunnel for patched games allows a player.
const PACKETS: f64 = 400.0;
const BYTES: f64 = 65536.0;
/// How often an idle port looks whether it is still wanted.
const CHECK: Duration = Duration::from_millis(500);

struct Port {
    socket: UdpSocket,
    number: u16,
    /// Where the viewer was last seen sending from, to this port.
    seen: Option<SocketAddr>,
    packets: u64,
    packet_limit: Buckets<()>,
    byte_limit: Buckets<()>,
}

#[derive(Default)]
struct Table {
    /// By (viewer, target).
    ports: HashMap<(u32, u32), Port>,
    /// Where each player's connection to the secure server comes from.
    players: HashMap<u32, SocketAddr>,
    inspector: Inspector,
    anomalies: u64,
    /// For protocol work: every datagram, as `sender length hex`.
    capture: Option<File>,
}

impl Table {
    /// Counts what a datagram from `sender` holds. Nothing is held back.
    fn watch(&mut self, sender: u32, datagram: &[u8], now: Instant) {
        if let Some(capture) = &mut self.capture {
            let _ = writeln!(
                capture,
                "{sender} {} {}",
                datagram.len(),
                crate::hex(datagram)
            );
        }
        let found = self.inspector.inspect(sender, datagram, now);
        for event in found.events {
            let label = match event {
                Event::PowerPlay { .. } => "event=\"power_play\"",
                Event::Wreck { .. } => "event=\"wreck\"",
                Event::Takedown { .. } => "event=\"takedown\"",
            };
            metrics::count("splitsecpc_race_events_total", label);
            log_debug!("Race tunnel: PID {sender} reports {event:?}");
        }
        for anomaly in found.anomalies {
            let label = match anomaly {
                Anomaly::Packet => "kind=\"packet\"",
                Anomaly::Bundle => "kind=\"bundle\"",
                Anomaly::EventLength => "kind=\"event_length\"",
                Anomaly::CarNumber => "kind=\"car_number\"",
                Anomaly::Steering => "kind=\"steering\"",
            };
            metrics::count("splitsecpc_race_anomalies_total", label);
            // Not every one, or a game that always does it would fill the log.
            self.anomalies += 1;
            if self.anomalies.is_power_of_two() || self.anomalies.is_multiple_of(1000) {
                log_warn!(
                    "Race tunnel: unexpected {anomaly:?} from PID {sender}, {} in all (forwarded)",
                    self.anomalies
                );
            }
        }
    }
}

pub struct RaceTunnel {
    /// The address players are told, and the first port to use.
    ip: Ipv4Addr,
    first: u16,
    table: Arc<Mutex<Table>>,
}

impl RaceTunnel {
    pub fn new(ip: Ipv4Addr, first_port: u16) -> Self {
        let capture = std::env::var("SPLITSECPC_CAPTURE_RACE")
            .ok()
            .and_then(|path| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .ok()
            });
        RaceTunnel {
            ip,
            first: first_port,
            table: Arc::new(Mutex::new(Table {
                capture,
                ..Table::default()
            })),
        }
    }

    pub fn ip(&self) -> Ipv4Addr {
        self.ip
    }

    pub fn ports(&self) -> usize {
        self.table.lock().expect("tunnel lock").ports.len()
    }

    /// Where `pid` is signed in from. Without it they have no tunnel.
    pub fn set_player(&mut self, pid: u32, address: SocketAddr) {
        let mut table = self.table.lock().expect("tunnel lock");
        table.players.insert(pid, address);
        // They may have moved.
        for (key, port) in &mut table.ports {
            if key.0 == pid {
                port.seen = None;
            }
        }
    }

    /// Frees every port to or from a player who has gone.
    pub fn forget(&mut self, pid: u32) {
        let mut table = self.table.lock().expect("tunnel lock");
        table.players.remove(&pid);
        // Each port's thread then closes it.
        table.ports.retain(|key, _| key.0 != pid && key.1 != pid);
    }

    /// The players and the ports in use, to reopen after a restart.
    pub fn save(&self) -> Vec<u8> {
        let table = self.table.lock().expect("tunnel lock");
        let mut w = Writer::default().u32(table.players.len() as u32);
        for (&pid, address) in &table.players {
            w = w.u32(pid).string(&address.to_string());
        }
        w = w.u32(table.ports.len() as u32);
        for (&(viewer, target), port) in &table.ports {
            let seen = port.seen.map(|a| a.to_string()).unwrap_or_default();
            w = w.u32(viewer).u32(target).u16(port.number).string(&seen);
        }
        w.0
    }

    pub fn restore(&mut self, data: &[u8]) -> Option<()> {
        let mut r = Reader(data);
        for _ in 0..r.u32()? {
            let (pid, address) = (r.u32()?, r.string()?.parse().ok()?);
            self.set_player(pid, address);
        }
        for _ in 0..r.u32()? {
            let (viewer, target, number) = (r.u32()?, r.u32()?, r.u16()?);
            let seen = r.string()?.parse().ok();
            let mut table = self.table.lock().expect("tunnel lock");
            if let Err(error) = self.bind(&mut table, (viewer, target), number) {
                log_warn!("Race tunnel: reopening port {number} failed: {error}");
                continue;
            }
            table.ports.get_mut(&(viewer, target))?.seen = seen;
        }
        Some(())
    }

    /// The port on which `viewer` reaches `target`, opening both directions.
    pub fn port(&mut self, viewer: u32, target: u32) -> io::Result<u16> {
        self.open(target, viewer)?;
        self.open(viewer, target)
    }

    /// Whom `viewer` means by one of our ports.
    pub fn target(&self, viewer: u32, number: u16) -> Option<u32> {
        let table = self.table.lock().expect("tunnel lock");
        table
            .ports
            .iter()
            .find(|(key, port)| key.0 == viewer && port.number == number)
            .map(|(key, _)| key.1)
    }

    fn open(&mut self, viewer: u32, target: u32) -> io::Result<u16> {
        let mut table = self.table.lock().expect("tunnel lock");
        if let Some(port) = table.ports.get(&(viewer, target)) {
            return Ok(port.number);
        }
        if !table.players.contains_key(&viewer) || !table.players.contains_key(&target) {
            return Err(io::Error::other("a player is not signed in"));
        }
        if table.ports.keys().filter(|key| key.0 == viewer).count() >= MAX_PORTS_EACH {
            return Err(io::Error::other("a player has too many tunnel ports"));
        }
        // A port just freed may not be closed yet: then the next one will do.
        let end = self.first.saturating_add(MAX_PORTS);
        for number in self.first..end {
            if table.ports.values().all(|port| port.number != number)
                && self.bind(&mut table, (viewer, target), number).is_ok()
            {
                log_info!("Race tunnel: port {number} carries PID {viewer} to PID {target}");
                return Ok(number);
            }
        }
        Err(io::Error::other("no tunnel port left"))
    }

    fn bind(&self, table: &mut Table, key: (u32, u32), number: u16) -> io::Result<()> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, number))?;
        socket.set_read_timeout(Some(CHECK))?;
        let receiver = socket.try_clone()?;
        table.ports.insert(
            key,
            Port {
                socket,
                number,
                seen: None,
                packets: 0,
                packet_limit: Buckets::new(PACKETS, PACKETS),
                byte_limit: Buckets::new(BYTES, BYTES),
            },
        );
        let shared = Arc::clone(&self.table);
        thread::spawn(move || forward(receiver, shared, key, number));
        Ok(())
    }
}

/// Runs until the port is freed, which closes the socket.
fn forward(socket: UdpSocket, table: Arc<Mutex<Table>>, key: (u32, u32), number: u16) {
    let (viewer, target) = key;
    let mut buffer = [0; 65535];
    loop {
        let received = socket.recv_from(&mut buffer);
        let mut table = table.lock().expect("tunnel lock");
        if table
            .ports
            .get(&key)
            .is_none_or(|port| port.number != number)
        {
            return;
        }
        let (length, from) = match received {
            Ok(received) => received,
            Err(error)
                if is_transient(&error)
                    || matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                continue
            }
            Err(error) => return log_error!("Race tunnel: receiving failed: {error}"),
        };
        metrics::received(metrics::RACE_TUNNEL, length);
        if table.players.get(&viewer).map(SocketAddr::ip) != Some(from.ip()) {
            metrics::dropped("reason=\"unknown_source\"");
            continue;
        }
        let now = Instant::now();
        let Some(port) = table.ports.get_mut(&key) else {
            return;
        };
        if !port.packet_limit.allow(&(), now) || !port.byte_limit.spend(&(), length as f64, now) {
            metrics::dropped("reason=\"rate_limit\"");
            continue;
        }
        // Where their game sends from, which need not be the port the server sees.
        port.seen = Some(from);
        port.packets += 1;
        let packets = port.packets;
        table.watch(viewer, &buffer[..length], now);
        let fallback = table.players.get(&target).copied();
        let back = table.ports.get(&(target, viewer));
        let Some((back, destination)) = back.and_then(|b| Some((b, b.seen.or(fallback)?))) else {
            metrics::dropped("reason=\"no_destination\"");
            continue;
        };
        let result = back.socket.send_to(&buffer[..length], destination);
        metrics::sent(metrics::RACE_TUNNEL, &result);
        metrics::observe(
            "splitsecpc_tunnel_forward_seconds",
            metrics::RACE_TUNNEL,
            now.elapsed(),
        );
        if let Err(error) = result {
            log_warn!("Race tunnel: sending to PID {target} failed: {error}");
        }
        if packets.is_power_of_two() || packets % 1000 == 0 {
            log_info!("Race tunnel: {packets} packets from PID {viewer} to PID {target}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn each_side_hears_the_other_from_the_port_it_sends_to() {
        let client = || {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            let timeout = Some(Duration::from_secs(5));
            socket.set_read_timeout(timeout).unwrap();
            socket
        };
        let (a, b) = (client(), client());
        let mut tunnel = RaceTunnel::new(Ipv4Addr::LOCALHOST, 41200);
        tunnel.set_player(1, a.local_addr().unwrap());
        tunnel.set_player(2, b.local_addr().unwrap());
        let to_b = tunnel.port(1, 2).unwrap();
        let to_a = tunnel.port(2, 1).unwrap();
        assert_ne!(to_a, to_b);
        assert_eq!(tunnel.target(1, to_b), Some(2));

        let mut buffer = [0; 16];
        a.send_to(b"hello", ("127.0.0.1", to_b)).unwrap();
        let (length, from) = b.recv_from(&mut buffer).unwrap();
        assert_eq!((&buffer[..length], from.port()), (&b"hello"[..], to_a));
        b.send_to(b"back", from).unwrap();
        let (length, from) = a.recv_from(&mut buffer).unwrap();
        assert_eq!((&buffer[..length], from.port()), (&b"back"[..], to_b));
    }

    #[test]
    fn serves_only_signed_in_players_and_frees_their_ports() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut tunnel = RaceTunnel::new(Ipv4Addr::LOCALHOST, 41400);
        tunnel.set_player(1, "192.0.2.1:9103".parse().unwrap());
        assert!(tunnel.port(1, 2).is_err());
        tunnel.set_player(2, socket.local_addr().unwrap());
        let to_b = tunnel.port(1, 2).unwrap();
        // This sender is not player 1, so player 2 hears nothing.
        socket.send_to(b"forged", ("127.0.0.1", to_b)).unwrap();
        assert!(socket.recv_from(&mut [0; 16]).is_err());

        tunnel.forget(1);
        assert_eq!(tunnel.target(1, to_b), None);
        // Closed by its thread, the port can be had again.
        thread::sleep(CHECK * 3);
        UdpSocket::bind(("0.0.0.0", to_b)).unwrap();
    }
}
