//! Looks at the traffic the race tunnel carries: counts what happens in races
//! and notes what no game was seen to send. It only watches; nothing is dropped
//! or changed. The format is in `docs/race-protocol.md`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::prudp;

/// A message is sent to each other player, and again until acknowledged.
const REPEATS: Duration = Duration::from_secs(5);
/// Messages remembered at once, so that a flood cannot use up memory.
const REMEMBERED: usize = 4096;

/// Datagrams of another kind that the games also send here, undecoded.
const PROBE: ([u8; 2], usize) = ([0x51, 0x51], 24);
const PORTS: [u8; 2] = [0x11, 0x11];

/// The steering values a car update was seen to hold.
const STEERING: [u8; 15] = [
    0, 18, 36, 54, 73, 91, 109, 127, 145, 163, 181, 200, 218, 236, 254,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anomaly {
    Packet,
    Bundle,
    EventLength,
    CarNumber,
    Steering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    PowerPlay { car: u32 },
    Wreck { car: u32 },
    Takedown { by: u32, car: u32 },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Findings {
    pub anomalies: Vec<Anomaly>,
    pub events: Vec<Event>,
}

#[derive(Default)]
pub struct Inspector {
    /// By sender and event message, when it was last counted.
    seen: HashMap<(u32, Vec<u8>), Instant>,
}

impl Inspector {
    /// What there is to say about a datagram that `sender` sent.
    pub fn inspect(&mut self, sender: u32, datagram: &[u8], now: Instant) -> Findings {
        let mut found = Findings::default();
        if datagram.starts_with(&PROBE.0) && datagram.len() == PROBE.1 {
            return found;
        }
        let mut rest = datagram;
        while !rest.is_empty() {
            let Some((packet, after)) = split_packet(rest) else {
                found.anomalies.push(Anomaly::Packet);
                break;
            };
            rest = after;
            if let Some(payload) = packet {
                self.bundle(sender, payload, now, &mut found);
            }
        }
        found
    }

    /// `size, 0x0f, (length, message)..., 0, one more byte`. Anything whose size
    /// does not say that it is one is left alone.
    fn bundle(&mut self, sender: u32, payload: &[u8], now: Instant, found: &mut Findings) {
        let mut data = payload;
        let size = number(&mut data);
        if size.map(|size| size as usize + 5) != Some(payload.len())
            || take(&mut data, 1) != Some(&[0x0f])
        {
            return;
        }
        loop {
            let message = match number(&mut data) {
                Some(0) => return,
                Some(length) => take(&mut data, length as usize),
                None => None,
            };
            let Some(message) = message else {
                found.anomalies.push(Anomaly::Bundle);
                return;
            };
            self.message(sender, message, now, found);
        }
    }

    fn message(&mut self, sender: u32, message: &[u8], now: Instant, found: &mut Findings) {
        // A car update.
        if message.len() == 29 && message[0] == 0x02 && message[5] == 0x01 {
            if !STEERING.contains(&message[26]) {
                found.anomalies.push(Anomaly::Steering);
            }
            return;
        }
        // An event: 20 bytes of header, then the body it gives the length of.
        if message.len() < 20 || message[0] != 0x0a {
            return;
        }
        let (header, body) = message.split_at(20);
        if usize::from(u16::from_le_bytes([header[18], header[19]])) != body.len() {
            found.anomalies.push(Anomaly::EventLength);
            return;
        }
        let word =
            |at: usize| u32::from_le_bytes([body[at], body[at + 1], body[at + 2], body[at + 3]]);
        let (cars, event) = match (header[17], body.len()) {
            (0x64, 20) => ([word(12); 2], Some(Event::PowerPlay { car: word(12) })),
            (0x67, 12) => (
                [word(0); 2],
                (word(4) == 1).then(|| Event::Wreck { car: word(0) }),
            ),
            (0x68, 16) => {
                let (by, car) = (u32::from(body[0]), u32::from(body[1]));
                ([by, car], Some(Event::Takedown { by, car }))
            }
            _ => return,
        };
        if cars.iter().any(|&car| car > 7) {
            found.anomalies.push(Anomaly::CarNumber);
            return;
        }
        let Some(event) = event else {
            return;
        };
        // The header differs from copy to copy, so it is not compared.
        let mut key = vec![header[17]];
        key.extend_from_slice(body);
        if self.seen.len() >= REMEMBERED {
            self.seen.retain(|_, at| now.duration_since(*at) < REPEATS);
            if self.seen.len() >= REMEMBERED {
                return;
            }
        }
        let before = self.seen.insert((sender, key), now);
        if before.is_none_or(|before| now.duration_since(before) >= REPEATS) {
            found.events.push(event);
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

/// The first packet's payload, if it is data that is whole, and what follows.
/// `None` if the datagram does not start with a packet.
fn split_packet(data: &[u8]) -> Option<(Option<&[u8]>, &[u8])> {
    let mut rest = data;
    let header = take(&mut rest, 10)?;
    if header[..2] != PORTS {
        return None;
    }
    let (kind, flags) = (header[2] & 0x7, header[2] >> 3);
    let mut fragment = 0;
    if kind == prudp::TYPE_SYN || kind == prudp::TYPE_CONNECT {
        take(&mut rest, 4)?;
    } else if kind == prudp::TYPE_DATA {
        fragment = take(&mut rest, 1)?[0];
    }
    let size = if flags & 0x8 != 0 {
        usize::from(u16::from_le_bytes(take(&mut rest, 2)?.try_into().ok()?))
    } else {
        rest.len().checked_sub(1)?
    };
    let payload = take(&mut rest, size)?;
    let length = data.len() - rest.len();
    let checksum = take(&mut rest, 1)?[0];
    // Unlike the server's traffic, keyed with nothing.
    if prudp::checksum_with(0, &data[..length]) != checksum {
        return None;
    }
    let whole = kind == prudp::TYPE_DATA && flags & prudp::FLAG_ACK == 0 && fragment == 0;
    Some((whole.then_some(payload), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unreliable data packet made up here, shaped like the games'.
    fn packet(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![
            0x11,
            0x11,
            prudp::TYPE_DATA | (0x8 << 3),
            1,
            0,
            0,
            0,
            0,
            1,
            0,
            0,
        ];
        out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        out.extend_from_slice(payload);
        out.push(prudp::checksum_with(0, &out));
        out
    }

    fn bundle(messages: &[&[u8]]) -> Vec<u8> {
        let mut list = Vec::new();
        for message in messages {
            list.extend_from_slice(&(message.len() as u32).to_le_bytes());
            list.extend_from_slice(message);
        }
        list.extend_from_slice(&0u32.to_le_bytes());
        let mut out = (list.len() as u32 + 1).to_le_bytes().to_vec();
        out.push(0x0f);
        out.extend(list);
        out.push(0);
        out
    }

    fn event(kind: u8, words: &[u32]) -> Vec<u8> {
        let mut out = vec![0; 20];
        out[0] = 0x0a;
        out[17] = kind;
        out[18] = 4 * words.len() as u8;
        out.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        out
    }

    fn car(steering: u8) -> Vec<u8> {
        let mut out = vec![0; 29];
        (out[0], out[5], out[26]) = (0x02, 0x01, steering);
        out
    }

    fn inspect(datagram: &[u8]) -> Findings {
        Inspector::default().inspect(1, datagram, Instant::now())
    }

    #[test]
    fn counts_each_event_once() {
        let wreck = event(0x67, &[4, 1, 100]);
        let back = event(0x67, &[4, 2, 200]);
        let play = event(0x64, &[7, 0, 0, 2, 300]);
        let takedown = event(0x68, &[0x0000_0402, 7, 0, 0]);
        let mut datagram = packet(&bundle(&[&wreck, &back, &car(127)]));
        datagram.extend(packet(&bundle(&[&play, &takedown])));
        let mut inspector = Inspector::default();
        let now = Instant::now();
        let found = inspector.inspect(1, &datagram, now);
        assert_eq!(found.anomalies, []);
        assert_eq!(
            found.events,
            [
                Event::Wreck { car: 4 },
                Event::PowerPlay { car: 2 },
                Event::Takedown { by: 2, car: 4 },
            ]
        );
        assert_eq!(inspector.inspect(1, &datagram, now).events, []);
        assert_eq!(
            inspector.inspect(1, &datagram, now + REPEATS).events.len(),
            3
        );
    }

    #[test]
    fn notes_what_no_game_sent() {
        let anomalies = |datagram: &[u8]| inspect(datagram).anomalies;
        let in_bundle = |message: &[u8]| anomalies(&packet(&bundle(&[message])));
        assert_eq!(in_bundle(&car(128)), [Anomaly::Steering]);
        assert_eq!(in_bundle(&event(0x67, &[8, 1, 0])), [Anomaly::CarNumber]);
        assert_eq!(
            in_bundle(&event(0x68, &[0x0900, 0, 0, 0])),
            [Anomaly::CarNumber]
        );
        let mut short = event(0x64, &[0; 5]);
        short.pop();
        assert_eq!(in_bundle(&short), [Anomaly::EventLength]);

        let mut overrun = bundle(&[&car(127)]);
        overrun[5] = 200;
        assert_eq!(anomalies(&packet(&overrun)), [Anomaly::Bundle]);

        let mut damaged = packet(&bundle(&[]));
        *damaged.last_mut().unwrap() ^= 1;
        assert_eq!(anomalies(&damaged), [Anomaly::Packet]);
        assert_eq!(anomalies(b"hello"), [Anomaly::Packet]);
    }

    #[test]
    fn leaves_alone_what_it_does_not_know() {
        let mut probe = [0; 24];
        probe[..2].copy_from_slice(&[0x51, 0x51]);
        assert_eq!(inspect(&probe), Findings::default());
        assert_eq!(inspect(&packet(b"something else")), Findings::default());
    }
}
