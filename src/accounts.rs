//! Game accounts. Only the Kerberos key derived from a password is stored, but
//! that key is all it takes to log in to the game, so guard the database.

use std::sync::Mutex;

use postgres::{Client, NoTls};

use crate::crypto::{self, derive_key};

pub const DEFAULT_DATABASE: &str = "host=/run/postgresql user=splitsecpclive dbname=splitsecpclive";

/// The game's password field takes this many characters.
pub const MAX_PASSWORD: usize = 16;

/// Nothing easy to confuse, as it is typed by hand into the game.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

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

impl Accounts for Database {
    fn by_name(&self, name: &str) -> Result<Option<Account>, String> {
        self.find(
            "SELECT pid, kerberos_key FROM accounts WHERE username = $1",
            &name,
        )
    }

    fn by_pid(&self, pid: u32) -> Result<Option<Account>, String> {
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

    #[test]
    fn passwords_fit_the_game() {
        let password = generate_password();
        assert_eq!(password.len(), 12);
        assert!(password.len() <= MAX_PASSWORD);
        assert!(password.bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(password, generate_password());
    }
}
