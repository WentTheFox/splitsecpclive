# splitsecpclive

A self-hostable multiplayer server and relay for [Split/Second](https://store.steampowered.com/app/297860/SplitSecond/), whose original servers were shut down relatively soon after launch.

> [!IMPORTANT]
> **You can sign in, open a public lobby and join it from a second game, invite another player into a private one and start a two-player race over a LAN.** Finishing a race and playing across different networks are untested. Every other signed-in player counts as your friend for now. Join notifications are experimental, friendships and invitations are lost on restart, and there are no leaderboards or relay for race traffic.

## How it works

The game looks for its server at `splitsecpclive.quazal.net`, UDP port `31120`. That name currently resolves to `127.0.0.1` in public DNS, so the game talks to your own machine without being modified. You can answer it there with the server, or run the relay to forward the traffic to a server elsewhere:

```
Split/Second ──UDP──> server (127.0.0.1:31120)

Split/Second ──UDP──> relay (127.0.0.1:31120) ──UDP──> server (anywhere)
```

## Building

You need Rust 1.88 or newer, and a PostgreSQL server to run the server.

```sh
cargo build --release
```

The binary ends up at `target/release/splitsecpclive` (`.exe` on Windows).

## Accounts

The server keeps accounts in PostgreSQL. Create a role and database once:

```sh
createuser splitsecpclive
createdb -O splitsecpclive splitsecpclive
```

Set `SPLITSECPC_DATABASE` to a PostgreSQL connection string if yours differs from the default (`host=/run/postgresql user=splitsecpclive dbname=splitsecpclive`). The table is created on first use.

```sh
splitsecpclive account YourName
```

This creates the account, or resets its password, and prints a new game password once. Names are case-sensitive, and the game's password field takes up to 16 characters.

> [!WARNING]
> The game's protocol is weak. The database holds a key derived from each password, which is enough to log in as that user, so never reuse a password from elsewhere and keep the database private.

## Running

Set `SPLITSECPC_NOTIFICATIONS=1` to tell players when others join or leave their lobby. It is off by default because the message layout is unverified.

Players connect to each other directly for races, on UDP port `9103` in the LAN setup tested so far, so their firewalls must allow it.

```
splitsecpclive server [listen]          default: 0.0.0.0:31120
splitsecpclive relay <remote> [listen]  default: 127.0.0.1:31120
splitsecpclive account <username> [-]   with -, reads the password from standard input
```

The server uses two UDP ports: the one given (authentication) and the next one up (secure server), so `31120` and `31121` by default. The relay forwards both.

 * **Server on the same machine as the game:** `splitsecpclive server`
 * **Server elsewhere:** run `splitsecpclive server` there with both ports reachable, and `splitsecpclive relay your.server.example:31120` on the machine running the game. The server tells the game to find the secure server at `SPLITSECPC_ADDRESS` (default `127.0.0.1`, which is right when using the relay)

Then launch Split/Second, go online and sign in.

### If the game doesn't reach you

Some routers and DNS resolvers refuse public answers that point to `127.0.0.1` (DNS rebind protection), and whoever controls `quazal.net` could change the record. In either case, add this line to your hosts file (`C:\Windows\System32\drivers\etc\hosts` on Windows, `/etc/hosts` on Linux):

```
127.0.0.1 splitsecpclive.quazal.net
```

## Helping out

The most useful thing right now is a log of what the game asks for. Run the server, use the online menus, and open an issue with the output; lines containing `TODO` are the unimplemented parts. Logs include IP addresses, usernames and session data, so remove what you don't want to publish.

## Protocol notes

The game uses Quazal Net-Z for (at least) its online features, and speaks PRUDP v0. The handshake packets are 15 bytes long:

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

**Checksum:** add up all complete little-endian 32-bit words of everything before the checksum byte. Then add the four bytes of that sum and any leftover bytes to `0xd2`, keeping the low 8 bits. `0xd2` was derived from captured packets.

Values of byte 3 seen so far:

| Value  | Meaning |
| ------ | ------- |
| `0x20` | SYN, wants an acknowledgement
| `0x08` | SYN acknowledgement (the game sent this when its own SYN was echoed back to it)
| `0x31` | CONNECT, reliable, wants an acknowledgement

### After the handshake

Verified against the game:

 * `DATA` packets carry a fragment ID, then a payload encrypted with RC4 key `CD&ML` (each packet on its own). The first decrypted byte is `0` when uncompressed
 * Requests are Quazal RMC calls: size, protocol ID with the high bit set, call ID, method ID, parameters
 * `Login` (protocol `0x0a`, method 1) sends only the username. The reply holds a ticket sealed (RC4 + HMAC-MD5) with the password MD5-hashed `65000 + PID % 1024` times
 * `RequestTicket` (`0x0a`, 3), then a `CONNECT` to the secure server with the ticket, then `Register` (`0x0b`, 1)
 * `GetDetailedList` (friends, `0x14`, 10) is requested repeatedly afterwards
 * Hosting a public race uses MatchMaking (`0x15`): `FindByType` (17) for `ATVGameSession`, then `RegisterGathering` (1), `Participate` (11), `LaunchSession` (26) and `UpdateGathering` (4)

### Captures

From the original experiment, which echoed packets back to the game with the virtual ports swapped. `RECV` is what the game sent.

```
RECV <<< 3f3120000000000000000000000062
SEND >>> 313f20000000000000000000000062
RECV <<< 3f310800000000000000503b4c7697
SEND >>> 313f0800000000000000503b4c7697
RECV <<< 3f31310d503b4c760100503b4c761b
```

```
RECV <<< 3f3120000000000000000000000062
SEND >>> 313f20000000000000000000000062
RECV <<< 3f3108000000000000002bc037bd29
SEND >>> 313f08000000000000002bc037bd29
RECV <<< 3f3131222bc037bd01002bc037bd54
```

```
RECV <<< 3f3120000000000000000000000062
SEND >>> 313f20000000000000000000000062
RECV <<< 3f31080000000000000004eb55f684
SEND >>> 313f080000000000000004eb55f684
RECV <<< 3f31310c04eb55f6010004eb55f6f5
```

## Roadmap

 * Verify race results, and public races (reportedly 3 players)
 * Verify notifications; a real, stored friends list
 * Relaying race traffic between players
 * A web service to register and manage game passwords
 * Find out how race traffic travels (possibly peer-to-peer)

## Thanks

 * [xenophobentx/back-on-air](https://github.com/xenophobentx/back-on-air) (MIT): the matchmaking, connection and delivery behaviour follows its replacement server. It is also a patch for the game with its own online server, further along than this one
 * [Kinnay/NintendoClients](https://github.com/Kinnay/NintendoClients) and its wiki (PRUDP, RMC, Kerberos)
 * [michal-kapala/acb-rdv](https://github.com/michal-kapala/acb-rdv), for the formats of the older PC games
 * [dead-game-entrepreneurs/quetzal](https://github.com/dead-game-entrepreneurs/quetzal), for the older friends protocol

## License

[MIT](LICENSE)
