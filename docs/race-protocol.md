# Race traffic

What the games send each other during a race. This was worked out from eight
captures of two PCs with unmodded games, all through this server's race tunnel, seen
from one of the two machines. Direct game-to-game traffic was not captured.

Each statement is marked:

- **Confirmed**: matches every captured packet, or a deliberate test.
- **Likely**: fits the data, but has had no test that could disprove it.
- **Guess**: an idea to test.

Offsets count bytes from 0. Numbers are little-endian.

## Packets

**Confirmed.** The same PRUDP framing as the server traffic, with two
differences: nothing is encrypted, and the checksum is computed with `0` where
server traffic uses `0xd2`. One datagram often holds several packets.

| Bytes | Field |
|---|---|
| 2 | `11 11` |
| 1 | type (low 3 bits) and flags (high 5 bits) |
| 1 | session |
| 4 | signature |
| 2 | sequence number |
| 4 | connection signature, `SYN` and `CONNECT` only |
| 1 | fragment number, `DATA` only |
| 2 | payload size, if flag `0x8` is set |
| n | payload |
| 1 | checksum |

## Message bundles

**Confirmed** for payloads whose fifth byte is `0x0f`. Car updates and power
plays travel in these.

| Bytes | Field |
|---|---|
| 4 | size: the payload length minus 5 |
| 1 | `0x0f` |
| 4 + n | a message length, then the message; repeated |
| 4 | `0`, ending the list |
| 1 | unknown |

Car updates are sent unreliably (PRUDP flags `0x08`), power plays and other
one-off messages reliably (`0x0e`).

Some unreliable payloads have `0x0a` as their fifth byte (30 and 42 bytes long)
and are not decoded.

## Car update (29 bytes, type `0x02`)

**Likely.** Each machine sends four cars, its player's and three AI cars, about
every 233 ms.

| Offset | Size | Field |
|---|---|---|
| 0 | 1 | `0x02` |
| 1 | 4 | object ID of the car |
| 5 | 1 | `0x01` in car updates; unknown |
| 6 | 23 | car state, below |

Offsets within the car state:

| Offset | Field | Status |
|---|---|---|
| 0–5 | Position as three half-precision floats, wrapping within some larger cell. Where the cell number is sent is unknown. | Likely |
| 6–11 | Velocity: all zero in a paused or stopped car. Number format unknown. | Likely |
| 12–17 | Orientation, sharing byte 13 with the pedals below. | Guess |
| 13, bits 4–5 | Accelerate, 0–3. A held key or full trigger gives 3. | Confirmed |
| 13, bits 6–7 | Brake or reverse, 0–3. A held key or full trigger gives 3. | Confirmed |
| 18–19 | Millisecond clock, wrapping at 32768. | Likely |
| 20 | Steering, 15 levels from `0x00` (full left) through `0x7f` (centre) to `0xfe` (full right). | Confirmed |
| 21 | Follows the car's place on the track: repeats each lap. | Likely |
| 22 | Unknown. | |

Tested with a keyboard and an Xbox controller. The 15 steering levels are
`0, 18, 36, 54, 73, 91, 109, 127, 145, 163, 181, 200, 218, 236, 254`; no car in
any capture sent another value. The controller's triggers gave pedal values 0,
2 and 3; some other cars also send 1.

## Events (type `0x0a`)

**Confirmed**: every captured message of type `0x0a` in a bundle has this
shape.

| Offset | Size | Field |
|---|---|---|
| 0 | 1 | `0x0a` |
| 1 | 16 | partly constant, not decoded |
| 17 | 1 | kind of event |
| 18 | 2 | body length: the message length minus 20 |
| 20 | n | body |

Kinds seen: `0x64` power play, `0x67` car state, `0x68` takedown and `0x6f`
race progress, below, and the undecoded `0x00` and `0x69`.

### Car state (kind `0x67`, 32 bytes)

| Offset | Size | Field | Status |
|---|---|---|---|
| 20 | 4 | car, 0–7 | Confirmed |
| 24 | 4 | state | |
| 28 | 4 | millisecond timestamp | Likely |

| State | Meaning | Status |
|---|---|---|
| 1 | wrecked | Confirmed: four filmed wrecks |
| 2, then 3 | back on the track, about 3.4 s after the wreck | Confirmed |
| 3 alone | placed on the track at the start, every car | Likely |
| 4, 5 | sent around the end of a race | Guess |

AI cars report their wrecks the same way.

### Power play (kind `0x64`, 40 bytes)

**Confirmed**: four power plays fired by the player each produced one of these.
AI cars use it too.

| Offset | Size | Field | Status |
|---|---|---|---|
| 20 | 4 | which power play on the track | Likely |
| 24 | 4 | unknown | |
| 28 | 4 | unknown | |
| 32 | 4 | car that fired it, 0–7 | Confirmed |
| 36 | 4 | millisecond timestamp | Likely |

With two machines, the captured machine only sent power plays for even car
numbers and the other only for odd ones. How cars are shared out among more
players is unknown.

No field has been found that separates level 1 from level 2.

### Takedown (kind `0x68`, 36 bytes)

| Offset | Size | Field | Status |
|---|---|---|---|
| 20 | 1 | car that caused the wreck | Confirmed |
| 21 | 1 | car that was wrecked | Confirmed |
| 22 | 2 | unknown | |
| 24 | 4 | the power play responsible, as in its own message | Confirmed |
| 28 | 8 | `ff ff 00 00 ff ff 00 00` | |

In 46 of 46 captured, the car at offset 20 had fired a power play with the same
ID in the 15 seconds before, and in 45 the car at offset 21 reported a wreck
within a second. A power play wrecking two cars sends two. Wrecks from hitting
the scenery send none.

### Race progress (kind `0x6f`, 21 bytes)

**Likely.** One byte at offset 20 rising from 0 to 100, about every 5 seconds,
matching the lobby's "in progress" percentage.

## Other messages

Seen but not decoded: 22-byte type `0x02` messages naming a car object, other
kinds of event, and types `0x08`, `0x0b` and `0x10`. Joining a race also sends
player names, car model names, lobby settings as `KEY=value` text and station
addresses.

Not found yet: the power play meter, and lap and finish times. A complete race
was searched for the times on its results screen, and no server call was seen in
the 20 seconds after it.

## Watching in the race tunnel

The race tunnel forwards race data as it is. Because it is not encrypted,
`src/raceprotocol.rs` also reads it, drops nothing, and counts:

- power plays, wrecks and takedowns, once each however often they are sent
  (`splitsecpc_race_events_total`);
- anomalies, also logged (`splitsecpc_race_anomalies_total`): a datagram that is
  not PRUDP packets with good checksums, a bundle that overruns, an event whose
  body length does not match, a car number above 7, or a steering byte that is
  not one of the 15 levels.

The eight captures this was written from, replayed through it, raise no
anomaly. It has not run against a live game.

Counts include AI cars and are only what the games claim. They are not kept per
player: which car number is a person's has only been seen on the host.

Anything dropped later should first have stayed quiet for many real races. Not
checked yet: whether a sender claims another's car, and how often power plays
can happen. Datagrams of 24 bytes starting `51 51` are also sent through the
tunnel and are not decoded.

## Capturing

Record UDP to and from the server with a tool such as `pktmon`, and a video of
the game beside it. Change one input at a time. Captures hold sign-in traffic,
player names and addresses: keep them out of the repository and do not share
them.
