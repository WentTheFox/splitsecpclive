//! The game server's private API: game accounts, blocks and statistics. The
//! game server owns those tables now; the website never touches them directly.
//! See `docs/game-web-split.md` in the game server repository.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Deserialize, Serialize)]
pub struct Account {
    pub pid: i32,
    pub username: String,
}

#[derive(Debug, Deserialize)]
pub struct Created {
    pub pid: i32,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct Password {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Block {
    pub pid: i32,
    pub blocked_pid: i32,
    pub account: String,
    pub blocked: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Now {
    pub players: i32,
    pub lobbies: i32,
    pub lobby_players: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Day {
    pub day: String,
    pub players: i64,
    pub peak_players: i32,
    pub sign_ins: i32,
    pub lobbies: i32,
    pub new_accounts: i64,
}

#[derive(Debug, Deserialize)]
pub struct Statistics {
    pub now: Option<Now>,
    pub days: Vec<Day>,
}

#[derive(Deserialize)]
struct Accounts {
    accounts: Vec<Account>,
}

#[derive(Deserialize)]
struct Blocks {
    blocks: Vec<Block>,
}

/// A refusal the website may show, or a failure it may not.
#[derive(Debug)]
pub enum Error {
    /// The API answered 400, 404 or 409; the message is for the player, and
    /// `code` is a fixed word (`taken`, `too_many`, `invalid`, `not_found`).
    Refused { code: String, message: String },
    /// The API is down, misconfigured, or answered 5xx.
    Unavailable(String),
}

impl Error {
    pub fn message(&self) -> &str {
        match self {
            Error::Refused { message, .. } | Error::Unavailable(message) => message,
        }
    }
}

/// A server in this process, for tests: the website's tests run without the
/// game server, against a stand-in that speaks this API.
static TEST_SERVER: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();

/// Points the client at a stand-in server, once per process. A deployment uses
/// `GAME_API_URL` and `GAME_API_TOKEN` instead.
#[doc(hidden)]
pub fn set_test_server(url: String, token: String) {
    let _ = TEST_SERVER.set((url, token));
}

fn base() -> Result<String, Error> {
    if let Some((url, _)) = TEST_SERVER.get() {
        return Ok(url.clone());
    }
    std::env::var("GAME_API_URL")
        .ok()
        .filter(|url| !url.is_empty())
        .ok_or_else(|| Error::Unavailable("the game server is not configured".to_string()))
}

fn token() -> Result<String, Error> {
    if let Some((_, token)) = TEST_SERVER.get() {
        return Ok(token.clone());
    }
    std::env::var("GAME_API_TOKEN")
        .ok()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| Error::Unavailable("the game server is not configured".to_string()))
}

pub async fn accounts(user_id: i64) -> Result<Vec<Account>, Error> {
    let path = format!("/api/v1/accounts?user_id={user_id}");
    Ok(get::<Accounts>(&path).await?.accounts)
}

pub async fn blocks(user_id: i64) -> Result<Vec<Block>, Error> {
    let path = format!("/api/v1/blocks?user_id={user_id}");
    Ok(get::<Blocks>(&path).await?.blocks)
}

pub async fn create(user_id: i64, username: String, password: Option<String>) -> Result<Created, Error> {
    post(
        "/api/v1/accounts",
        &serde_json::json!({
            "user_id": user_id,
            "username": username,
            "password": password,
        }),
    )
    .await
}

pub async fn claim(user_id: i64, username: String, password: String) -> Result<Account, Error> {
    post(
        "/api/v1/accounts/claim",
        &serde_json::json!({
            "user_id": user_id,
            "username": username,
            "password": password,
        }),
    )
    .await
}

pub async fn claim_key(user_id: i64, tag: String, password: String) -> Result<Account, Error> {
    post(
        "/api/v1/accounts/claim-key",
        &serde_json::json!({
            "user_id": user_id,
            "tag": tag,
            "password": password,
        }),
    )
    .await
}

pub async fn reset_password(user_id: i64, pid: i32, password: Option<String>) -> Result<Password, Error> {
    post(
        &format!("/api/v1/accounts/{pid}/password"),
        &serde_json::json!({ "user_id": user_id, "password": password }),
    )
    .await
}

pub async fn unblock(user_id: i64, pid: i32, blocked_pid: i32) -> Result<(), Error> {
    let _: serde_json::Value = post(
        "/api/v1/blocks/unblock",
        &serde_json::json!({
            "user_id": user_id,
            "pid": pid,
            "blocked_pid": blocked_pid,
        }),
    )
    .await?;
    Ok(())
}

pub async fn statistics() -> Result<Statistics, Error> {
    get("/api/v1/statistics").await
}

async fn get<T: DeserializeOwned + Send + 'static>(path: &str) -> Result<T, Error> {
    let path = path.to_string();
    tokio::task::spawn_blocking(move || request("GET", &path, None))
        .await
        .map_err(|error| Error::Unavailable(error.to_string()))?
}

async fn post<T: DeserializeOwned + Send + 'static>(path: &str, body: &serde_json::Value) -> Result<T, Error> {
    let path = path.to_string();
    let body = serde_json::to_vec(body).map_err(|error| Error::Unavailable(error.to_string()))?;
    tokio::task::spawn_blocking(move || request("POST", &path, Some(body)))
        .await
        .map_err(|error| Error::Unavailable(error.to_string()))?
}

fn request<T: DeserializeOwned>(method: &str, path: &str, body: Option<Vec<u8>>) -> Result<T, Error> {
    let base = base()?;
    let base = base.trim_end_matches('/');
    let Some(raw) = base.strip_prefix("http://") else {
        return Err(Error::Unavailable(
            "GAME_API_URL must start with http:// (the API is not HTTPS)".to_string(),
        ));
    };
    let (host, port) = match raw.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() => (
            host,
            port.parse::<u16>()
                .map_err(|_| Error::Unavailable("GAME_API_URL has no valid port".to_string()))?,
        ),
        _ => (raw, 80),
    };
    let mut stream = TcpStream::connect((host, port))
        .map_err(|error| Error::Unavailable(format!("cannot reach the game server: {error}")))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(TIMEOUT)))
        .map_err(|error| Error::Unavailable(error.to_string()))?;

    let body = body.unwrap_or_default();
    let token = token()?;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .and_then(|()| stream.write_all(&body))
    .map_err(|error| Error::Unavailable(format!("cannot call the game server: {error}")))?;

    let mut reply = Vec::new();
    stream
        .read_to_end(&mut reply)
        .map_err(|error| Error::Unavailable(format!("cannot read the game server's answer: {error}")))?;
    let end = reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| Error::Unavailable("the game server's answer is malformed".to_string()))?;
    let head = std::str::from_utf8(&reply[..end])
        .map_err(|_| Error::Unavailable("the game server's answer is malformed".to_string()))?;
    let status: u16 = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| Error::Unavailable("the game server's answer has no status".to_string()))?;
    let body = &reply[end + 4..];
    if (200..300).contains(&status) {
        return serde_json::from_slice(body)
            .map_err(|error| Error::Unavailable(format!("the game server's answer is not JSON: {error}")));
    }
    let value = serde_json::from_slice::<serde_json::Value>(body).ok();
    let message = value
        .as_ref()
        .and_then(|value| value.get("error")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "the game server refused the request".to_string());
    let code = value
        .as_ref()
        .and_then(|value| value.get("code")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "refused".to_string());
    if matches!(status, 400 | 404 | 409) {
        Err(Error::Refused { code, message })
    } else {
        Err(Error::Unavailable(format!("status {status}: {message}")))
    }
}
