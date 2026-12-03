# splitsecpclive

My sorry, hopeless attempt at trying to reverse engineer the network requests made by the game [Split/Second](https://store.steampowered.com/app/297860/SplitSecond/) when it's trying to connect to its original multiplayer servers that were shot down relatively soon after the game's launch.

I don't know why anyone would actually want to use this, but I figured I might as well share my findings.

The game is using a protocol called PRUDP to try and connect to a server that used to reside at `splitsecpclive.quazal.net` on port `31120`. The communication uses packets with 15-byte payloads. The game is using Quazal Net-Z for (at least) the online functionality.

## Packet layout

The game speaks PRUDP v0. All 15-byte packets captured so far follow this layout:

| Bytes | Description |
| ----- | ----------- |
| 1     | Source virtual port
| 2     | Destination virtual port
| 3     | Type (low 3 bits) and flags (high 5 bits)
| 4     | Session ID
| 5-8   | Packet signature
| 9-10  | Sequence ID (little-endian)
| 11-14 | Connection signature (SYN and CONNECT)
| 15    | Checksum

The checksum is the sum of all little-endian 32-bit words, whose four bytes are then added to any leftover bytes and `0xd2`, keeping the low 8 bits.

## Identified message types

 * `0x20`: SYN, wants an acknowledgement
 * `0x08`: SYN acknowledgement (the game sent this when its own SYN was echoed back to it)
 * `0x31`: CONNECT, reliable, wants an acknowledgement

## Running

The game connects to `splitsecpclive.quazal.net`, which currently resolves to `127.0.0.1` in public DNS, so no change to the game is needed. If your router or resolver blocks that answer (DNS rebind protection), add `127.0.0.1 splitsecpclive.quazal.net` to your hosts file (`C:\Windows\System32\drivers\etc\hosts`).

Build with `cargo build --release`, then use one of:

 * **Server on the same machine as the game:** `splitsecpclive server`
 * **Server elsewhere:** run `splitsecpclive server` there (UDP port `31120` must be reachable), and `splitsecpclive relay your.server.example:31120` on the machine running the game

Then launch Split/Second and try to go online. Run the tests with `cargo test`.

The server only handles the SYN and CONNECT handshake so far, and its replies have not yet been verified against the game. Anything else is logged.

## Example outputs

Captured with the original echo experiment.

```
LSTN 0.0.0.0:31120 (IPv4)
RECV <<< 3f3120000000000000000000000062 (15 bytes)
SEND >>> 313f20000000000000000000000062 (15 bytes)
RECV <<< 3f310800000000000000503b4c7697 (15 bytes)
SEND >>> 313f0800000000000000503b4c7697 (15 bytes)
RECV <<< 3f31310d503b4c760100503b4c761b (15 bytes)
????? received
CLSD
```

```
LSTN 0.0.0.0:31120 (IPv4)
RECV <<< 3f3120000000000000000000000062 (15 bytes)
SEND >>> 313f20000000000000000000000062 (15 bytes)
RECV <<< 3f3108000000000000002bc037bd29 (15 bytes)
SEND >>> 313f08000000000000002bc037bd29 (15 bytes)
RECV <<< 3f3131222bc037bd01002bc037bd54 (15 bytes)
????? received
CLSD
```

```
LSTN 0.0.0.0:31120 (IPv4)
RECV <<< 3f3120000000000000000000000062 (15 bytes)
SEND >>> 313f20000000000000000000000062 (15 bytes)
RECV <<< 3f31080000000000000004eb55f684 (15 bytes)
SEND >>> 313f080000000000000004eb55f684 (15 bytes)
RECV <<< 3f31310c04eb55f6010004eb55f6f5 (15 bytes)
????? received
CLSD
```

## TODO

 * Verify the handshake against the game
 * Capture and decode what follows CONNECT
 * Login, matchmaking and sessions
 * Find out how race traffic travels (possibly peer-to-peer)

## Thanks

The following resources helped me to get even this far:

 * [Kinnay/NintendoClients wiki (PRUDP Protocol)](https://github.com/Kinnay/NintendoClients/wiki/PRUDP-Protocol)
