//! What the website's statistics page shows. The server only sends events to a
//! thread of its own, so that the database never holds up a packet.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;

use postgres::{Client, NoTls};

/// The players in public and in private lobbies of one mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModeCounts {
    pub public: usize,
    pub private: usize,
}

/// What is going on at the moment, by the PIDs involved. Game accounts linked to
/// one website account are counted as one player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Now {
    pub players: Vec<u32>,
    pub lobbies: usize,
    pub lobby_players: Vec<u32>,
    /// Race, elimination and survival, in that order.
    pub modes: [ModeCounts; 3],
}

#[derive(Debug)]
enum Event {
    SignIn(u32),
    /// The current numbers, and how many lobbies were opened since the last.
    Now(Now, Opened),
}

/// The lobbies opened since the last event. The owners are the PIDs that
/// opened ones still open; a lobby removed before this report has no owner any
/// more, so it is counted as not the operator's.
#[derive(Debug, Default)]
struct Opened {
    owners: Vec<u32>,
    removed: u32,
}

struct Recorder {
    events: Sender<Event>,
    /// The numbers last sent, and the ID of the newest lobby then.
    last: Mutex<(Option<Now>, u32)>,
}

static RECORDER: OnceLock<Recorder> = OnceLock::new();

/// Starts recording. `last_lobby` is the newest lobby ID already counted.
pub fn start(url: &str, last_lobby: u32) {
    let (events, received) = mpsc::channel();
    let last = Mutex::new((None, last_lobby));
    if RECORDER.set(Recorder { events, last }).is_ok() {
        let url = url.to_string();
        thread::spawn(move || write(&url, received));
    }
}

pub fn sign_in(pid: u32) {
    if let Some(recorder) = RECORDER.get() {
        let _ = recorder.events.send(Event::SignIn(pid));
    }
}

/// Records the numbers if they differ from the last ones. `lobby_owners` holds
/// the open lobbies as `(id, owner)`, for telling whose new lobbies these are.
pub fn now(now: Now, last_lobby: u32, lobby_owners: &[(u32, u32)]) {
    let Some(recorder) = RECORDER.get() else {
        return;
    };
    let mut last = recorder.last.lock().expect("statistics lock");
    if last.0.as_ref() != Some(&now) || last.1 != last_lobby {
        let opened = last_lobby.saturating_sub(last.1);
        let owners: Vec<u32> = lobby_owners
            .iter()
            .filter(|(id, _)| *id > last.1 && *id <= last_lobby)
            .map(|(_, owner)| *owner)
            .collect();
        // A lobby opened and removed before this report is not in the map.
        let removed = opened.saturating_sub(owners.len() as u32);
        *last = (Some(now.clone()), last_lobby);
        let _ = recorder
            .events
            .send(Event::Now(now, Opened { owners, removed }));
    }
}

fn write(url: &str, events: Receiver<Event>) {
    let mut client: Option<Client> = None;
    for event in events {
        if client.as_ref().is_none_or(Client::is_closed) {
            client = Client::connect(url, NoTls).ok();
        }
        // An event that cannot be stored is dropped.
        let result = match client.as_mut() {
            Some(client) => store(client, &event).map_err(|e| e.to_string()),
            None => Err("the database is unreachable".to_string()),
        };
        if let Err(error) = result {
            log_warn!("Statistics: not recorded: {error}");
        }
    }
}

fn number(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn pids(pids: &[u32]) -> Vec<i32> {
    pids.iter()
        .map(|&pid| i32::try_from(pid).unwrap_or(i32::MAX))
        .collect()
}

fn store(client: &mut Client, event: &Event) -> Result<(), postgres::Error> {
    match *event {
        Event::SignIn(pid) => {
            let pid = i32::try_from(pid).unwrap_or(i32::MAX);
            // The operator's own accounts do not sign in on the public charts.
            client.execute(
                "WITH ignored AS (
                     SELECT EXISTS (
                         SELECT 1 FROM accounts a
                         WHERE a.pid = $1
                           AND (EXISTS (SELECT 1 FROM stats_ignored_users u
                                        WHERE u.user_id = a.user_id)
                                OR EXISTS (SELECT 1 FROM stats_ignored_pids i
                                           WHERE i.pid = a.pid))
                     ) AS value
                 ),
                 allowed AS (SELECT NOT value AS ok FROM ignored),
                 recorded AS (
                     INSERT INTO daily_players (day, pid)
                     SELECT CURRENT_DATE, $1 FROM allowed WHERE ok
                     ON CONFLICT DO NOTHING
                     RETURNING 1
                 )
                 INSERT INTO daily_stats (day, sign_ins)
                 SELECT CURRENT_DATE, 1 FROM allowed WHERE ok
                 ON CONFLICT (day) DO UPDATE SET sign_ins = daily_stats.sign_ins + 1",
                &[&pid],
            )?;
            client.execute(
                "DELETE FROM daily_players WHERE day <= CURRENT_DATE - 30",
                &[],
            )?;
        }
        Event::Now(ref now, ref opened) => {
            // A player is a website account, or a game account not linked to one.
            let (players, lobby_players) = (pids(&now.players), pids(&now.lobby_players));
            let opened_owners = pids(&opened.owners);
            client.execute(
                "WITH counted AS (
                     SELECT
                         (SELECT count(DISTINCT coalesce(a.user_id, -p.pid::bigint))
                          FROM unnest($1::integer[]) AS p(pid)
                          LEFT JOIN accounts a ON a.pid = p.pid)::integer AS players,
                         (SELECT count(DISTINCT coalesce(a.user_id, -p.pid::bigint))
                          FROM unnest($1::integer[]) AS p(pid)
                          LEFT JOIN accounts a ON a.pid = p.pid
                          WHERE NOT EXISTS (SELECT 1 FROM stats_ignored_users u
                                            WHERE u.user_id = a.user_id)
                            AND NOT EXISTS (SELECT 1 FROM stats_ignored_pids i
                                            WHERE i.pid = p.pid))::integer AS peak,
                         (SELECT count(DISTINCT coalesce(a.user_id, -p.pid::bigint))
                          FROM unnest($3::integer[]) AS p(pid)
                          LEFT JOIN accounts a ON a.pid = p.pid)::integer AS lobby_players,
                         ((SELECT count(*)
                           FROM unnest($10::integer[]) AS o(pid)
                           WHERE NOT EXISTS (
                               SELECT 1 FROM accounts a
                               WHERE a.pid = o.pid
                                 AND (EXISTS (SELECT 1 FROM stats_ignored_users u
                                              WHERE u.user_id = a.user_id)
                                      OR EXISTS (SELECT 1 FROM stats_ignored_pids i
                                                 WHERE i.pid = a.pid))
                           ))::integer + $11::integer) AS opened
                 ),
                 current AS (
                     INSERT INTO server_now (
                         id, players, lobbies, lobby_players,
                         race_public, race_private,
                         elimination_public, elimination_private,
                         survival_public, survival_private
                     )
                     SELECT 1, players, $2, lobby_players, $4, $5, $6, $7, $8, $9
                     FROM counted
                     ON CONFLICT (id) DO UPDATE SET
                         players = excluded.players,
                         lobbies = excluded.lobbies,
                         lobby_players = excluded.lobby_players,
                         race_public = excluded.race_public,
                         race_private = excluded.race_private,
                         elimination_public = excluded.elimination_public,
                         elimination_private = excluded.elimination_private,
                         survival_public = excluded.survival_public,
                         survival_private = excluded.survival_private
                     RETURNING 1
                 )
                 INSERT INTO daily_stats (day, peak_players, lobbies)
                 SELECT CURRENT_DATE, peak, opened
                 FROM counted
                 WHERE peak > 0 OR opened > 0
                 ON CONFLICT (day) DO UPDATE SET
                     peak_players = greatest(daily_stats.peak_players, excluded.peak_players),
                     lobbies = daily_stats.lobbies + excluded.lobbies",
                &[
                    &players,
                    &number(now.lobbies),
                    &lobby_players,
                    &number(now.modes[0].public),
                    &number(now.modes[0].private),
                    &number(now.modes[1].public),
                    &number(now.modes[1].private),
                    &number(now.modes[2].public),
                    &number(now.modes[2].private),
                    &opened_owners,
                    &i32::try_from(opened.removed).unwrap_or(i32::MAX),
                ],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a migrated database. Everything is rolled back.
    #[test]
    #[ignore]
    fn events_are_added_up_per_day() {
        let url = std::env::var("SPLITSECPC_DATABASE")
            .unwrap_or_else(|_| crate::accounts::DEFAULT_DATABASE.to_string());
        let mut client = Client::connect(&url, NoTls).unwrap();
        client
            .batch_execute(
                "BEGIN;
                 DELETE FROM daily_stats;
                 DELETE FROM daily_players;
                 DELETE FROM stats_ignored_users;
                 DELETE FROM stats_ignored_pids",
            )
            .unwrap();
        let now = |players: &[u32]| Now {
            players: players.to_vec(),
            lobbies: 1,
            lobby_players: players.to_vec(),
            modes: Default::default(),
        };
        // Two game accounts of one website account, and one of nobody's. The
        // website user ID is a plain number here: the game database has no
        // `users` table (docs/game-web-split.md).
        client
            .batch_execute(
                "INSERT INTO accounts (pid, username, kerberos_key, user_id)
                     VALUES (9000001, 'stats one', '\\x00000000000000000000000000000000', 9000001),
                            (9000002, 'stats two', '\\x00000000000000000000000000000000', 9000001);
                 INSERT INTO stats_ignored_users (user_id) VALUES (9000001)",
            )
            .unwrap();
        for event in [
            Event::SignIn(7),
            Event::SignIn(7),
            Event::Now(
                now(&[9000001, 9000002, 8, 9]),
                Opened {
                    owners: vec![9000001, 8],
                    removed: 0,
                },
            ),
            Event::Now(
                now(&[8]),
                Opened {
                    owners: vec![8],
                    removed: 0,
                },
            ),
        ] {
            store(&mut client, &event).unwrap();
        }
        let row = client
            .query_one(
                "SELECT peak_players, lobbies, sign_ins,
                        (SELECT count(*) FROM daily_players) FROM daily_stats",
                &[],
            )
            .unwrap();
        let day: (i32, i32, i32, i64) = (row.get(0), row.get(1), row.get(2), row.get(3));
        assert_eq!(day, (2, 2, 2, 1));
        client.batch_execute("ROLLBACK").unwrap();
    }
}
