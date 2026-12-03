# splitsecpclive

Self-hostable multiplayer server and UDP relay for the game Split/Second, reverse engineered from its traffic. `README.md` has usage, the packet layout and the captures.

## Status

Verified with the game (2026-12-03): sign-in (`Login` to `Register`), an empty friends list, and hosting a public race lobby (WAITING FOR PLAYERS). The lobby run had Back on Air installed with `online_server = 127.0.0.1`, `online_autologin = false`, `online_relay = off`.

Also verified: a second game (over the LAN, through the relay) joining a public lobby; both screens listed both players. That used NAT probe forwarding, `RequestURLs`, join notifications (`SPLITSECPC_NOTIFICATIONS=1`, which the game answered successfully) and direct UDP 9103 between the two machines.

Private game invitations, verified: the friends list (`0x14/10`, `01 00` for friends, `02 01` for pending requests, which the game accepts by itself with `0x14/3`), `InviteParticipants` (`0x15/5`), `GetInvitationsReceived` (`0x15/10`, entries gathering, guest, message) and `AcceptInvitation` (`0x15/6`), which joins without a `Participate`. Listing a player as a pending request without answering `0x14/3` hangs sign-in.

A two-player race started from a private lobby (Start Game) over the LAN. The server received no further calls when it started, so race traffic goes directly between the games (inferred; UDP 9103 was open both ways).

That race finished with results listing both players (one as DNF when the countdown ran out), again with no server calls.

Both games then returned to the lobby, and a second race started from it.

Also verified: with direct game-to-game traffic blocked by firewall, `SPLITSECPC_RACE_RELAY` (`src/racerelay.rs`) carried a lobby and a race between the two machines on one LAN. So the games need no patch to be relayed, at least there. Not verified across routers.

On `SIGTERM`/`SIGINT` the server saves sessions and lobbies to `server_state` and restores them if restarted within 5 minutes (verified: two games in a private lobby carried on across a restart; the joiner quit, the host acknowledged the leave notification, was invited again, rejoined and raced). Killing it any other way strands them: they hang on leaving a lobby. Bump `STATE_VERSION` when the saved format changes.

Not verified: public (3 player) races, play across different networks, whether notifications are required, lobby-closed notifications, and the matchmaking methods neither game has called.

Constraints:

 * The game's password field takes at most 16 characters, rejects some special characters and can't be pasted into.
 * `Login` carries no password, so the server stores the derived Kerberos key, one per username.
 * Planned: registration, 2FA and passkeys in `web/`, issuing these game passwords (so far only the framework skeleton and migrations). "Sign in through Steam" (OpenID 2.0) is wanted there; it can't authenticate the game itself.

Open questions:

 * Across routers, the race relay is untested; the direct connection may need NAT traversal.

## Layout

 * `src/main.rs`: command line (`server`, `relay`, `account`)
 * `src/prudp.rs`: packet parsing, encoding and checksum
 * `src/rmc.rs`: remote method calls and their data types
 * `src/crypto.rs`: RC4, key derivation, ticket sealing
 * `src/server.rs`: authentication and secure servers
 * `src/matchmaking.rs`: lobbies, in memory
 * `src/accounts.rs`: PostgreSQL accounts and game passwords
 * `src/relay.rs`: forwarder for both ports
 * `src/racerelay.rs`: experimental server relay for race traffic
 * `web/`: Laravel for Rust app, its own crate and binary, so deploying it never restarts the game server

## Conventions

 * All database schema changes are Laravel migrations in `web/database/migrations`; the game server never creates tables.
 * `cargo test` in `web/` needs a database role with CREATEDB; the local `splitsecpclive` role lacks it, so those tests have not passed here.
 * Rust, with few external crates (in the game server). The original JavaScript experiment was deliberately replaced; it's only in git history.
 * Before finishing a change: `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test`.
 * The captures in `src/prudp.rs` are real packets sent by the game and must round-trip byte for byte. Never edit them to make a test pass; add new ones as they are captured.
 * Mark protocol claims as verified (seen from the game) or assumed, in comments and docs.
 * Keep `README.md` in step with what actually works.
 * The setup relies on public DNS resolving `splitsecpclive.quazal.net` to `127.0.0.1`, which this project doesn't necessarily control. Keep the hosts file method documented.
