//! Experimental: carries the traffic between two players, which they otherwise
//! send each other directly. Off by default, and meant for testing on a LAN.
//!
//! For each player looking at another there is one port: what the viewer sends
//! there is forwarded to the target, from the port on which the target knows the
//! viewer. Whether the game works like this is not yet verified: its own
//! traffic may carry addresses.
//!
//! Not safe on a public server: until a player has been heard from, the address
//! they registered themselves is sent to, and ports are never freed.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::is_transient;
use crate::rmc::{Reader, Writer};

const MAX_PORTS: usize = 64;

struct Port {
    socket: UdpSocket,
    number: u16,
    /// Where the viewer was last seen sending from, to this port.
    seen: Option<SocketAddr>,
    packets: u64,
}

#[derive(Default)]
struct Table {
    /// By (viewer, target).
    ports: HashMap<(u32, u32), Port>,
    /// The addresses each player registered, the first being where to try.
    addresses: HashMap<u32, Vec<SocketAddr>>,
}

pub struct RaceTunnel {
    /// The address players are told, and the first port to use.
    ip: Ipv4Addr,
    next: u16,
    table: Arc<Mutex<Table>>,
}

impl RaceTunnel {
    pub fn new(ip: Ipv4Addr, first_port: u16) -> Self {
        RaceTunnel {
            ip,
            next: first_port,
            table: Arc::default(),
        }
    }

    pub fn ip(&self) -> Ipv4Addr {
        self.ip
    }

    pub fn set_addresses(&mut self, pid: u32, addresses: Vec<SocketAddr>) {
        let mut table = self.table.lock().expect("tunnel lock");
        table.addresses.insert(pid, addresses);
        // They may have moved.
        for (key, port) in &mut table.ports {
            if key.0 == pid {
                port.seen = None;
            }
        }
    }

    /// The ports in use, to reopen with the same numbers after a restart.
    pub fn save(&self) -> Vec<u8> {
        let table = self.table.lock().expect("tunnel lock");
        let mut w = Writer::default().u32(table.ports.len() as u32);
        for (&(viewer, target), port) in &table.ports {
            let seen = port.seen.map(|a| a.to_string()).unwrap_or_default();
            w = w.u32(viewer).u32(target).u16(port.number).string(&seen);
        }
        w.0
    }

    /// Call after the players' addresses have been set.
    pub fn restore(&mut self, data: &[u8]) -> Option<()> {
        let mut r = Reader(data);
        for _ in 0..r.u32()? {
            let (viewer, target, number) = (r.u32()?, r.u32()?, r.u16()?);
            let seen = r.string()?.parse().ok();
            // Opening takes the next number, so ask for the saved one.
            let next = self.next;
            self.next = number;
            let opened = self.open(viewer, target);
            self.next = next.max(number.saturating_add(1));
            if let Err(error) = opened {
                log_warn!("Race tunnel: reopening port {number} failed: {error}");
                continue;
            }
            let mut table = self.table.lock().expect("tunnel lock");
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
        if table.ports.len() >= MAX_PORTS {
            return Err(io::Error::other("no tunnel port left"));
        }
        let number = self.next;
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, number))?;
        self.next += 1;
        let receiver = socket.try_clone()?;
        table.ports.insert(
            (viewer, target),
            Port {
                socket,
                number,
                seen: None,
                packets: 0,
            },
        );
        log_info!("Race tunnel: port {number} carries PID {viewer} to PID {target}");
        let shared = Arc::clone(&self.table);
        thread::spawn(move || forward(receiver, shared, viewer, target));
        Ok(number)
    }
}

fn forward(socket: UdpSocket, table: Arc<Mutex<Table>>, viewer: u32, target: u32) {
    let mut buffer = [0; 65535];
    loop {
        let (length, from) = match socket.recv_from(&mut buffer) {
            Ok(received) => received,
            Err(error) if is_transient(&error) => continue,
            Err(error) => return log_error!("Race tunnel: receiving failed: {error}"),
        };
        let mut table = table.lock().expect("tunnel lock");
        let known = |ip: IpAddr| {
            table
                .addresses
                .get(&viewer)
                .is_some_and(|all| all.iter().any(|a| a.ip() == ip))
        };
        if !known(from.ip()) {
            continue;
        }
        let fallback = table
            .addresses
            .get(&target)
            .and_then(|a| a.first().copied());
        let Some(back) = table.ports.get_mut(&(target, viewer)) else {
            continue;
        };
        let Some(destination) = back.seen.or(fallback) else {
            continue;
        };
        if let Err(error) = back.socket.send_to(&buffer[..length], destination) {
            log_warn!("Race tunnel: sending to {destination} failed: {error}");
        }
        let Some(port) = table.ports.get_mut(&(viewer, target)) else {
            continue;
        };
        port.seen = Some(from);
        port.packets += 1;
        if port.packets.is_power_of_two() || port.packets % 1000 == 0 {
            log_info!(
                "Race tunnel: {} packets from PID {viewer} ({from}) to PID {target} ({destination})",
                port.packets
            );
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
        tunnel.set_addresses(1, vec![a.local_addr().unwrap()]);
        tunnel.set_addresses(2, vec![b.local_addr().unwrap()]);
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
}
