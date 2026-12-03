//! Game accounts. Only the Kerberos key derived from a password is stored, but
//! that key is all it takes to log in to the game, so guard the database.

use std::sync::Mutex;

use crate::metrics::Timer;
use postgres::fallible_iterator::FallibleIterator;
use postgres::{Client, NoTls};

use crate::crypto::{self, derive_key, principal_key};

pub const DEFAULT_DATABASE: &str = "host=/run/postgresql user=splitsecpclive dbname=splitsecpclive";

/// The game's password field takes this many characters.
pub const MAX_PASSWORD: usize = 16;

/// Nothing easy to confuse, as it is typed by hand into the game.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789!#$%&+=?@*.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account {
    pub pid: u32,
    pub key: [u8; 16],
}

impl Account {
    pub fn new(pid: u32, password: &str) -> Self {
        let key = derive_key(password.as_bytes(), pid);
        Account { pid, key }
    }
}

pub fn generate_password() -> String {
    // Bytes past the last whole multiple would make some characters likelier.
    let limit = 256 - 256 % ALPHABET.len();
    std::iter::repeat_with(crypto::random::<1>)
        .map(|[byte]| usize::from(byte))
        .filter(|&byte| byte < limit)
        .map(|byte| char::from(ALPHABET[byte % ALPHABET.len()]))
        .take(12)
        .collect()
}

pub trait Accounts: Send + Sync {
    fn by_name(&self, name: &str) -> Result<Option<Account>, String>;
    fn by_pid(&self, pid: u32) -> Result<Option<Account>, String>;

    /// An account asked for by the game itself, which sends the password hashed
    /// 65000 times. False if the name is taken.
    fn create(&self, _name: &str, _hash: [u8; 16]) -> Result<bool, String> {
        Ok(false)
    }

    fn set_hash(&self, _pid: u32, _hash: [u8; 16]) -> Result<bool, String> {
        Ok(false)
    }

    /// Every block, as (who blocked, whom).
    fn blocks(&self) -> Result<Vec<(u32, u32)>, String> {
        Ok(Vec::new())
    }

    fn set_block(&self, _pid: u32, _other: u32, _blocked: bool) -> Result<(), String> {
        Ok(())
    }
}

/// The names the game may create accounts under: 1 to 16 of a safe subset.
pub fn valid_name(name: &str) -> bool {
    const RESERVED: [&str; 8] = [
        "guest",
        "admin",
        "administrator",
        "root",
        "system",
        "server",
        "quazal",
        "moderator",
    ];
    (1..=16).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.ends_with(' ')
        && !name.contains("  ")
        && !RESERVED.contains(&name.to_lowercase().as_str())
}

/// The `-XYZ` suffix of a name made by Back on Air's automatic sign-in, which
/// stays the same when the player renames themselves.
fn automatic_tag(name: &str) -> Option<&str> {
    let tag = name.get(name.len().checked_sub(4)?..)?;
    let mut bytes = tag.bytes();
    (bytes.next() == Some(b'-') && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
        .then_some(tag)
}

pub struct Database {
    url: String,
    client: Mutex<Client>,
}

fn account(row: postgres::Row) -> Result<Account, String> {
    let pid: i32 = row.get(0);
    let key: &[u8] = row.get(1);
    Ok(Account {
        pid: pid.try_into().map_err(|_| "negative PID")?,
        key: key.try_into().map_err(|_| "key of the wrong length")?,
    })
}

impl Database {
    pub fn connect(url: &str) -> Result<Self, postgres::Error> {
        // The tables come from the migrations in `web/`.
        let client = Client::connect(url, NoTls)?;
        Ok(Database {
            url: url.to_string(),
            client: Mutex::new(client),
        })
    }

    /// Creates the account, or replaces the password of an existing one.
    pub fn set_password(&self, name: &str, password: &str) -> Result<Account, postgres::Error> {
        let mut client = self.client.lock().expect("database lock");
        let mut transaction = client.transaction()?;
        transaction.batch_execute("LOCK TABLE accounts IN EXCLUSIVE MODE")?;
        let pid: i32 = match transaction
            .query_opt("SELECT pid FROM accounts WHERE username = $1", &[&name])?
        {
            Some(row) => row.get(0),
            None => transaction
                .query_one("SELECT nextval('account_pid')::integer", &[])?
                .get(0),
        };
        // The sequence starts at 1000 and stops where integer does.
        let account = Account::new(pid.unsigned_abs(), password);
        transaction.execute(
            "INSERT INTO accounts (pid, username, kerberos_key) VALUES ($1, $2, $3)
             ON CONFLICT (pid) DO UPDATE SET kerberos_key = excluded.kerberos_key",
            &[&pid, &name, &&account.key[..]],
        )?;
        // Whoever is signed in with the old password is signed out.
        transaction.execute(
            "SELECT pg_notify('passwords', $1::text)",
            &[&pid.to_string()],
        )?;
        transaction.commit()?;
        Ok(account)
    }

    /// Keeps the server's state for its next start.
    pub fn save_state(&self, data: &[u8]) -> Result<(), postgres::Error> {
        let mut client = self.client.lock().expect("database lock");
        client.execute(
            "INSERT INTO server_state (id, data, saved_at) VALUES (1, $1, LOCALTIMESTAMP)
             ON CONFLICT (id) DO UPDATE SET data = excluded.data, saved_at = excluded.saved_at",
            &[&data],
        )?;
        Ok(())
    }

    /// Removes the saved state, returning it if it is recent enough for games
    /// to still be waiting.
    pub fn take_state(&self) -> Result<Option<Vec<u8>>, postgres::Error> {
        let mut client = self.client.lock().expect("database lock");
        let row = client.query_opt(
            "DELETE FROM server_state WHERE id = 1
             RETURNING data, saved_at > LOCALTIMESTAMP - interval '5 minutes'",
            &[],
        )?;
        Ok(row.filter(|row| row.get(1)).map(|row| row.get(0)))
    }

    fn find(
        &self,
        query: &str,
        value: &(dyn postgres::types::ToSql + Sync),
    ) -> Result<Option<Account>, String> {
        let mut client = self.client.lock().map_err(|e| e.to_string())?;
        // The database may have been restarted since the last login.
        if client.is_closed() {
            *client = Client::connect(&self.url, NoTls).map_err(|e| e.to_string())?;
        }
        let row = client
            .query_opt(query, &[value])
            .map_err(|e| e.to_string())?;
        row.map(account).transpose()
    }
}

/// A change made outside this server, which it hears of from the database.
pub enum Change {
    /// All blocks, after one changed (and once at the start).
    Blocks(Vec<(u32, u32)>),
    /// This PID got a new password on the website or the command line. A change
    /// the game makes itself is not announced: it stays signed in.
    Password(u32),
}

/// Passes on changes for as long as the database connection lasts.
pub fn watch(url: &str, mut changed: impl FnMut(Change)) -> Result<(), String> {
    let database = Database::connect(url).map_err(|e| e.to_string())?;
    let mut listener = Client::connect(url, NoTls).map_err(|e| e.to_string())?;
    listener
        .batch_execute("LISTEN blocks; LISTEN passwords")
        .map_err(|e| e.to_string())?;
    // Read after listening, so that no change falls between the two.
    changed(Change::Blocks(database.blocks()?));
    loop {
        let mut notifications = listener.notifications();
        let mut waiting = notifications.blocking_iter();
        let notification = waiting
            .next()
            .map_err(|e| e.to_string())?
            .ok_or("the database closed the connection")?;
        if notification.channel() == "passwords" {
            if let Ok(pid) = notification.payload().parse() {
                changed(Change::Password(pid));
            }
        } else {
            changed(Change::Blocks(database.blocks()?));
        }
    }
}

/// Names differing only in case count as the same.
const NAME_TAKEN: &str = "SELECT 1 FROM accounts WHERE lower(username) = lower($1) AND pid <> $2";

impl Accounts for Database {
    fn blocks(&self) -> Result<Vec<(u32, u32)>, String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        let mut client = self.client.lock().map_err(|e| e.to_string())?;
        let rows = client
            .query("SELECT pid, blocked_pid FROM blocks", &[])
            .map_err(|e| e.to_string())?;
        Ok(rows
            .iter()
            .map(|row| {
                let (pid, other): (i32, i32) = (row.get(0), row.get(1));
                (pid.unsigned_abs(), other.unsigned_abs())
            })
            .collect())
    }

    fn set_block(&self, pid: u32, other: u32, blocked: bool) -> Result<(), String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        let pid = i32::try_from(pid).map_err(|e| e.to_string())?;
        let other = i32::try_from(other).map_err(|e| e.to_string())?;
        let query = if blocked {
            "INSERT INTO blocks (pid, blocked_pid) VALUES ($1, $2) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM blocks WHERE pid = $1 AND blocked_pid = $2"
        };
        let mut client = self.client.lock().map_err(|e| e.to_string())?;
        // The database may have been restarted since.
        if client.is_closed() {
            *client = Client::connect(&self.url, NoTls).map_err(|e| e.to_string())?;
        }
        client
            .execute(query, &[&pid, &other])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn create(&self, name: &str, hash: [u8; 16]) -> Result<bool, String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        let error = |e: postgres::Error| e.to_string();
        let mut client = self.client.lock().map_err(|e| e.to_string())?;
        let mut transaction = client.transaction().map_err(error)?;
        transaction
            .batch_execute("LOCK TABLE accounts IN EXCLUSIVE MODE")
            .map_err(error)?;
        // The automatic sign-in of a renamed player: the same hash under the
        // same tag is the same account, which is renamed.
        let mut existing = None;
        if let Some(tag) = automatic_tag(name) {
            let rows = transaction
                .query(
                    "SELECT pid, kerberos_key FROM accounts WHERE right(username, 4) = $1",
                    &[&tag],
                )
                .map_err(error)?;
            for row in rows {
                let account = account(row)?;
                if account.key == principal_key(account.pid, hash) {
                    existing = Some(account.pid as i32);
                }
            }
        }
        let own = existing.unwrap_or(0);
        if transaction
            .query_opt(NAME_TAKEN, &[&name, &own])
            .map_err(error)?
            .is_some()
        {
            return Ok(false);
        }
        match existing {
            Some(pid) => transaction.execute(
                "UPDATE accounts SET username = $1 WHERE pid = $2",
                &[&name, &pid],
            ),
            None => {
                let pid: i32 = transaction
                    .query_one("SELECT nextval('account_pid')::integer", &[])
                    .map_err(error)?
                    .get(0);
                let key = principal_key(pid.unsigned_abs(), hash);
                transaction.execute(
                    "INSERT INTO accounts (pid, username, kerberos_key) VALUES ($1, $2, $3)",
                    &[&pid, &name, &&key[..]],
                )
            }
        }
        .map_err(error)?;
        transaction.commit().map_err(error)?;
        Ok(true)
    }

    fn set_hash(&self, pid: u32, hash: [u8; 16]) -> Result<bool, String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        let key = principal_key(pid, hash);
        let pid = i32::try_from(pid).map_err(|e| e.to_string())?;
        let mut client = self.client.lock().map_err(|e| e.to_string())?;
        client
            .execute(
                "UPDATE accounts SET kerberos_key = $1 WHERE pid = $2",
                &[&&key[..], &pid],
            )
            .map(|rows| rows == 1)
            .map_err(|e| e.to_string())
    }

    fn by_name(&self, name: &str) -> Result<Option<Account>, String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        self.find(
            "SELECT pid, kerberos_key FROM accounts WHERE username = $1",
            &name,
        )
    }

    fn by_pid(&self, pid: u32) -> Result<Option<Account>, String> {
        let _timer = Timer::start("splitsecpc_database_query_seconds", "");
        let Ok(pid) = i32::try_from(pid) else {
            return Ok(None);
        };
        self.find(
            "SELECT pid, kerberos_key FROM accounts WHERE pid = $1",
            &pid,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_database() -> String {
        std::env::var("SPLITSECPC_DATABASE").unwrap_or_else(|_| DEFAULT_DATABASE.to_string())
    }

    /// Needs a migrated database: `cargo test -- --ignored`. Removes what it
    /// creates, though player IDs are used up.
    #[test]
    #[ignore]
    fn the_game_creates_renames_and_rekeys_accounts() {
        let database = Database::connect(&test_database()).unwrap();
        let (first, renamed) = ("zz test-Q7Z", "zz other-Q7Z");
        let clean = || {
            let mut client = database.client.lock().unwrap();
            client
                .execute("DELETE FROM accounts WHERE username LIKE 'zz %-Q7Z'", &[])
                .unwrap();
        };
        clean();
        assert_eq!(database.create(first, [1; 16]), Ok(true));
        let account = database.by_name(first).unwrap().unwrap();
        assert_eq!(account.key, principal_key(account.pid, [1; 16]));
        // Taken, whatever the case, unless the hash and tag show who it is.
        assert_eq!(database.create(&first.to_uppercase(), [2; 16]), Ok(false));
        assert_eq!(database.create(renamed, [1; 16]), Ok(true));
        assert_eq!(database.by_name(renamed).unwrap().unwrap().pid, account.pid);
        assert_eq!(database.set_hash(account.pid, [3; 16]), Ok(true));
        let key = database.by_pid(account.pid).unwrap().unwrap().key;
        assert_eq!(key, principal_key(account.pid, [3; 16]));
        clean();
    }

    #[test]
    #[ignore]
    fn blocks_are_stored_once_and_removed() {
        let database = Database::connect(&test_database()).unwrap();
        // Player IDs no account has.
        let pair = (2_000_000_001, 2_000_000_002);
        for _ in 0..2 {
            database.set_block(pair.0, pair.1, true).unwrap();
        }
        let stored = database.blocks().unwrap();
        assert_eq!(stored.iter().filter(|&&b| b == pair).count(), 1);
        database.set_block(pair.0, pair.1, false).unwrap();
        assert!(!database.blocks().unwrap().contains(&pair));
    }

    #[test]
    #[ignore]
    fn block_changes_are_announced() {
        let (sender, seen) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            watch(&test_database(), |change| {
                if let Change::Blocks(blocks) = change {
                    drop(sender.send(blocks));
                }
            })
        });
        let wait = std::time::Duration::from_secs(5);
        let pair = (2_000_000_003, 2_000_000_004);
        // Other tests change blocks too, so wait for the state asked for.
        let until = |stored: bool| {
            while seen.recv_timeout(wait).unwrap().contains(&pair) != stored {}
        };
        seen.recv_timeout(wait).unwrap();
        let database = Database::connect(&test_database()).unwrap();
        database.set_block(pair.0, pair.1, true).unwrap();
        until(true);
        database.set_block(pair.0, pair.1, false).unwrap();
        until(false);
    }
    #[test]
    #[ignore]
    fn a_password_set_on_the_command_line_is_announced() {
        let (sender, seen) = std::sync::mpsc::channel();
        std::thread::spawn(move || watch(&test_database(), |change| drop(sender.send(change))));
        let wait = std::time::Duration::from_secs(5);
        // The blocks read at the start: now it is listening.
        seen.recv_timeout(wait).unwrap();
        let database = Database::connect(&test_database()).unwrap();
        let account = database.set_password("zz announced", "first").unwrap();
        loop {
            if let Change::Password(pid) = seen.recv_timeout(wait).unwrap() {
                if pid == account.pid {
                    break;
                }
            }
        }
    }

    #[test]
    fn names_the_game_may_register() {
        for name in ["Fox", "Went The Fox", "racer-A1B", "a-b_c", "x"] {
            assert!(valid_name(name), "{name}");
        }
        for name in [
            "",
            "Guest",
            " fox",
            "fox ",
            "a  b",
            "seventeen letters",
            // These turn the game's name field into asterisks.
            "a.b",
            "a@b",
            "a*b",
            "f\u{f6}x",
        ] {
            assert!(!valid_name(name), "{name}");
        }
        assert_eq!(automatic_tag("racer-A1B"), Some("-A1B"));
        assert_eq!(automatic_tag("racer-a1b"), None);
    }

    #[test]
    fn passwords_fit_the_game() {
        let password = generate_password();
        assert_eq!(password.len(), 12);
        assert!(password.len() <= MAX_PASSWORD);
        assert!(password.bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(password, generate_password());
    }
}
