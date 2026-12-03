//! A stand-in for the game server's private API, for the website's tests. Each
//! test binary starts one on a free port and shares it; each test uses its own
//! user ID and distinct names, so they do not see each other's accounts.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, Once, OnceLock};
use std::time::Duration;

use app::models::User;
use serde_json::{Value, json};

pub const TOKEN: &str = "test-token";

static NEXT_USER: AtomicU64 = AtomicU64::new(10_000);

/// A website user whose ID no other test's user has, so that the stub's
/// per-user account limit does not spill between tests.
pub async fn user() -> laravel::Result<User> {
    let id = NEXT_USER.fetch_add(1, Ordering::Relaxed);
    User::factory().state(move |user, _| user.id(id)).create().await
}

/// The most game accounts one user may own, as on the game server.
const MAX_ACCOUNTS: usize = 5;

pub struct Account {
    pub pid: i32,
    pub username: String,
    pub key: Vec<u8>,
    pub user_id: Option<i64>,
}

pub struct State {
    pub accounts: Vec<Account>,
    pub blocks: Vec<(i32, i32)>,
    next_pid: i32,
}

impl State {
    pub fn owner_of(&self, username: &str) -> Option<i64> {
        self.accounts
            .iter()
            .find(|account| account.username == username)
            .and_then(|account| account.user_id)
    }

    pub fn pid_of(&self, username: &str) -> Option<i32> {
        self.accounts
            .iter()
            .find(|account| account.username == username)
            .map(|account| account.pid)
    }

    pub fn key_of(&self, username: &str) -> Option<Vec<u8>> {
        self.accounts
            .iter()
            .find(|account| account.username == username)
            .map(|account| account.key.clone())
    }

    pub fn owned(&self, user_id: i64) -> usize {
        self.accounts
            .iter()
            .filter(|account| account.user_id == Some(user_id))
            .count()
    }

    /// An account as the game would make it: the key comes from the password.
    pub fn add(&mut self, pid: i32, username: &str, password: &str, user_id: Option<i64>) {
        let key = app::game::derive_key(password, pid.unsigned_abs()).to_vec();
        self.accounts.push(Account {
            pid,
            username: username.to_string(),
            key,
            user_id,
        });
        self.next_pid = self.next_pid.max(pid.saturating_add(1));
    }

    pub fn block(&mut self, pid: i32, blocked: i32) {
        self.blocks.push((pid, blocked));
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static START: Once = Once::new();

/// Starts the stand-in once per test binary and points the website's client at
/// it.
pub fn start() {
    START.call_once(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("its address");
        app::game_api::set_test_server(format!("http://{address}"), TOKEN.to_string());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = answer(&mut stream);
            }
        });
    });
}

pub fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| {
            Mutex::new(State {
                accounts: Vec::new(),
                blocks: Vec::new(),
                next_pid: 5000,
            })
        })
        .lock()
        .expect("the stub's lock")
}

struct Request {
    method: String,
    path: String,
    query: String,
    authorization: Option<String>,
    body: Vec<u8>,
}

fn read(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut data = Vec::new();
    let mut buffer = [0u8; 1024];
    let header_end = loop {
        if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break at + 4;
        }
        let length = stream.read(&mut buffer)?;
        if length == 0 {
            return Ok(None);
        }
        data.extend_from_slice(&buffer[..length]);
    };
    let head = String::from_utf8_lossy(&data[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut words = lines.next().unwrap_or_default().split_whitespace();
    let method = words.next().unwrap_or_default().to_string();
    let target = words.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let authorization = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.trim().to_string());
    let length: usize = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0);
    let mut body = data[header_end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
    }
    body.truncate(length);
    Ok(Some(Request {
        method,
        path: path.to_string(),
        query: query.to_string(),
        authorization,
        body,
    }))
}

fn answer(stream: &mut TcpStream) -> std::io::Result<()> {
    let Some(request) = read(stream)? else {
        return Ok(());
    };
    let expected = format!("Bearer {TOKEN}");
    let (status, body) = if request.path == "/health" {
        (200, json!({ "ok": true }))
    } else if request.authorization.as_deref() != Some(expected.as_str()) {
        (401, json!({ "error": "unauthorized", "code": "unauthorized" }))
    } else {
        route(&request)
    };
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Internal Server Error",
    };
    let body = body.to_string();
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn route(request: &Request) -> (u16, Value) {
    let parts: Vec<&str> = request.path.trim_matches('/').split('/').collect();
    match (request.method.as_str(), parts.as_slice()) {
        ("GET", ["api", "v1", "accounts"]) => list_accounts(&request.query),
        ("POST", ["api", "v1", "accounts"]) => create(&request.body),
        ("POST", ["api", "v1", "accounts", "claim"]) => claim(&request.body),
        ("POST", ["api", "v1", "accounts", "claim-key"]) => claim_by_tag(&request.body),
        ("POST", ["api", "v1", "accounts", pid, "password"]) => reset_password(pid, &request.body),
        ("GET", ["api", "v1", "blocks"]) => list_blocks(&request.query),
        ("POST", ["api", "v1", "blocks", "unblock"]) => unblock(&request.body),
        ("GET", ["api", "v1", "statistics"]) => (200, statistics()),
        _ => (404, json!({ "error": "not found" })),
    }
}

fn parse(body: &[u8]) -> Option<Value> {
    serde_json::from_slice(body).ok()
}

fn not_found() -> (u16, Value) {
    (404, json!({ "error": "Not found.", "code": "not_found" }))
}

fn too_many() -> (u16, Value) {
    (
        409,
        json!({
            "error": "You already have the most game accounts one user may hold.",
            "code": "too_many"
        }),
    )
}

fn user_id(query: &str) -> Option<i64> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "user_id").then(|| value.parse().ok()).flatten()
    })
}

fn list_accounts(query: &str) -> (u16, Value) {
    let Some(user_id) = user_id(query) else {
        return (400, json!({ "error": "user_id is required" }));
    };
    let accounts: Vec<Value> = state()
        .accounts
        .iter()
        .filter(|account| account.user_id == Some(user_id))
        .map(|account| json!({ "pid": account.pid, "username": account.username }))
        .collect();
    (200, json!({ "accounts": accounts }))
}

fn create(body: &[u8]) -> (u16, Value) {
    let Some(value) = parse(body) else {
        return (400, json!({ "error": "invalid JSON" }));
    };
    let (Some(user_id), Some(username)) = (value["user_id"].as_i64(), value["username"].as_str()) else {
        return (400, json!({ "error": "user_id and username are required" }));
    };
    if !app::game::valid_name(username) {
        return (
            400,
            json!({ "error": "Use 1 to 16 letters, digits, spaces, dashes or underscores." }),
        );
    }
    let password = value["password"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(app::game::generate_password);
    if password.is_empty() || password.len() > 64 {
        return (400, json!({ "error": "The password must be 1 to 64 characters." }));
    }
    let mut state = state();
    if state.owned(user_id) >= MAX_ACCOUNTS {
        return too_many();
    }
    if state
        .accounts
        .iter()
        .any(|account| account.username.eq_ignore_ascii_case(username))
    {
        return (409, json!({ "error": "That name is taken.", "code": "taken" }));
    }
    let pid = state.next_pid;
    state.next_pid += 1;
    state.add(pid, username, &password, Some(user_id));
    (201, json!({ "pid": pid, "username": username, "password": password }))
}

fn claim(body: &[u8]) -> (u16, Value) {
    let Some(value) = parse(body) else {
        return (400, json!({ "error": "invalid JSON" }));
    };
    let (Some(user_id), Some(username), Some(password)) = (
        value["user_id"].as_i64(),
        value["username"].as_str(),
        value["password"].as_str(),
    ) else {
        return (400, json!({ "error": "user_id, username and password are required" }));
    };
    let mut state = state();
    if state.owned(user_id) >= MAX_ACCOUNTS {
        return too_many();
    }
    let Some(account) = state
        .accounts
        .iter_mut()
        .find(|account| account.username == username && account.user_id.is_none())
    else {
        return not_found();
    };
    if account.key != app::game::derive_key(password, account.pid.unsigned_abs()) {
        return not_found();
    }
    account.user_id = Some(user_id);
    (200, json!({ "pid": account.pid, "username": username }))
}

fn claim_by_tag(body: &[u8]) -> (u16, Value) {
    let Some(value) = parse(body) else {
        return (400, json!({ "error": "invalid JSON" }));
    };
    let (Some(user_id), Some(tag), Some(password)) = (
        value["user_id"].as_i64(),
        value["tag"].as_str(),
        value["password"].as_str(),
    ) else {
        return (400, json!({ "error": "user_id, tag and password are required" }));
    };
    if tag.len() != 4
        || !tag.starts_with('-')
        || !tag[1..]
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    {
        return (400, json!({ "error": "invalid tag" }));
    }
    let mut state = state();
    if state.owned(user_id) >= MAX_ACCOUNTS {
        return too_many();
    }
    let candidates: Vec<usize> = state
        .accounts
        .iter()
        .enumerate()
        .filter(|(_, account)| account.user_id.is_none() && account.username.ends_with(tag))
        .map(|(index, _)| index)
        .take(5)
        .collect();
    for index in candidates {
        let account = &mut state.accounts[index];
        if account.key == app::game::derive_key(password, account.pid.unsigned_abs()) {
            account.user_id = Some(user_id);
            return (200, json!({ "pid": account.pid, "username": account.username }));
        }
    }
    not_found()
}

fn reset_password(pid: &str, body: &[u8]) -> (u16, Value) {
    let Some(value) = parse(body) else {
        return (400, json!({ "error": "invalid JSON" }));
    };
    let (Ok(pid), Some(user_id)) = (pid.parse::<i32>(), value["user_id"].as_i64()) else {
        return (400, json!({ "error": "a valid PID and user_id are required" }));
    };
    let mut state = state();
    let Some(account) = state
        .accounts
        .iter_mut()
        .find(|account| account.pid == pid && account.user_id == Some(user_id))
    else {
        return not_found();
    };
    let password = app::game::generate_password();
    account.key = app::game::derive_key(&password, account.pid.unsigned_abs()).to_vec();
    (200, json!({ "username": account.username, "password": password }))
}

fn list_blocks(query: &str) -> (u16, Value) {
    let Some(user_id) = user_id(query) else {
        return (400, json!({ "error": "user_id is required" }));
    };
    let state = state();
    let blocks: Vec<Value> = state
        .blocks
        .iter()
        .filter_map(|&(pid, blocked)| {
            let account = state
                .accounts
                .iter()
                .find(|account| account.pid == pid && account.user_id == Some(user_id))?;
            let other = state.accounts.iter().find(|account| account.pid == blocked)?;
            Some(json!({
                "pid": pid,
                "blocked_pid": blocked,
                "account": account.username,
                "blocked": other.username
            }))
        })
        .collect();
    (200, json!({ "blocks": blocks }))
}

fn unblock(body: &[u8]) -> (u16, Value) {
    let Some(value) = parse(body) else {
        return (400, json!({ "error": "invalid JSON" }));
    };
    let (Some(user_id), Some(pid), Some(blocked)) = (
        value["user_id"].as_i64(),
        value["pid"].as_i64(),
        value["blocked_pid"].as_i64(),
    ) else {
        return (400, json!({ "error": "user_id, pid and blocked_pid are required" }));
    };
    let mut state = state();
    if !state
        .accounts
        .iter()
        .any(|account| account.pid as i64 == pid && account.user_id == Some(user_id))
    {
        return not_found();
    }
    let before = state.blocks.len();
    state
        .blocks
        .retain(|&(owner, other)| owner as i64 != pid || other as i64 != blocked);
    if state.blocks.len() == before {
        return not_found();
    }
    (200, json!({ "ok": true }))
}

/// Fixed numbers: the page's job is to show what the API sends, and the game
/// server's own tests cover how they are counted.
fn statistics() -> Value {
    json!({
        "now": { "players": 2, "lobbies": 1, "lobby_players": 2 },
        "days": [{
            "day": "2026-01-01",
            "players": 2,
            "peak_players": 4,
            "sign_ins": 9,
            "lobbies": 2,
            "new_accounts": 1
        }]
    })
}
