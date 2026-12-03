//! Linking a Steam account through Steam's OpenID 2.0 sign-in, which proves the
//! user's SteamID64. It does not sign anyone in to the website or the game.

use std::collections::BTreeMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::client;
use laravel::prelude::*;
use laravel::session::Session;

use crate::http::handlers::dashboard;
use crate::models::User;

const PROVIDER: &str = "https://steamcommunity.com/openid/login";
const NAMESPACE: &str = "http://specs.openid.net/auth/2.0";
const ANY_USER: &str = "http://specs.openid.net/auth/2.0/identifier_select";
const CLAIMED: &str = "https://steamcommunity.com/openid/id/";
const STATE: &str = "steam_state";

/// The name and picture on the public profile, which needs no API key. Either
/// may be missing; the link stands without them.
async fn profile(steam_id: &str) -> (Option<String>, Option<String>) {
    let url = format!("https://steamcommunity.com/profiles/{steam_id}?xml=1");
    let Ok(response) = client::get(url).await else {
        return (None, None);
    };
    let xml = response.text();
    let element = |name: &str| {
        let (_, rest) = xml.split_once(&format!("<{name}><![CDATA["))?;
        let (value, _) = rest.split_once("]]>")?;
        (!value.is_empty()).then(|| value.to_string())
    };
    let name = element("steamID").map(|name| name.chars().take(64).collect());
    // Only a picture Steam itself serves is shown.
    let avatar = element("avatarMedium").filter(|url| {
        url.strip_prefix("https://")
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(host, _)| host.ends_with(".steamstatic.com"))
    });
    (name, avatar)
}

/// What Steam sends back, with the "openid." prefixes.
type Answer = BTreeMap<String, String>;

fn site() -> String {
    laravel::config().app.url.trim_end_matches('/').to_string()
}

fn return_to(state: &str) -> String {
    format!("{}/steam/callback?state={state}", site())
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub async fn redirect(session: Session) -> laravel::Result<Redirect> {
    // Ties the answer to this browser, so nobody can link their Steam account to someone else.
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the OS random generator failed");
    let state: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    session.put(STATE, &state);

    let query: Vec<String> = [
        ("openid.ns", NAMESPACE),
        ("openid.mode", "checkid_setup"),
        ("openid.return_to", &return_to(&state)),
        ("openid.realm", &site()),
        ("openid.identity", ANY_USER),
        ("openid.claimed_id", ANY_USER),
    ]
    .iter()
    .map(|(key, value)| format!("{key}={}", encode(value)))
    .collect();

    Ok(Redirect::to(format!("{PROVIDER}?{}", query.join("&"))))
}

/// The SteamID64 the answer vouches for, if it is one to us from Steam that Steam confirms.
async fn verified(answer: &Answer, state: &str) -> laravel::Result<Option<String>> {
    let field = |name: &str| answer.get(name).map(String::as_str).unwrap_or_default();
    let claimed = field("openid.claimed_id");
    let steam_id = claimed.strip_prefix(CLAIMED).unwrap_or_default();
    // Only what Steam signed counts.
    let signed: Vec<&str> = field("openid.signed").split(',').collect();
    let covered = ["op_endpoint", "claimed_id", "identity", "return_to", "response_nonce"];
    if field("openid.mode") != "id_res"
        || field("openid.op_endpoint") != PROVIDER
        || field("openid.identity") != claimed
        || field("openid.return_to") != return_to(state)
        || !covered.iter().all(|name| signed.contains(name))
        || steam_id.len() != 17
        || !steam_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Ok(None);
    }

    // Steam checks its own signature: send back all it sent, asking whether that is genuine.
    let mut check: Vec<(&str, &str)> = answer
        .iter()
        .filter(|(name, _)| name.starts_with("openid.") && *name != "openid.mode")
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    check.push(("openid.mode", "check_authentication"));
    let response = client::post(PROVIDER).form(check).await?;
    let valid = response.text().lines().any(|line| line == "is_valid:true");

    Ok(valid.then(|| steam_id.to_string()))
}

pub async fn callback(user: Authenticated<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let answer: Answer = serde_urlencoded::from_str(request.uri().query().unwrap_or_default()).unwrap_or_default();
    let state: Option<String> = session.pull(STATE);
    let done = |message: &str| Ok(redirect!(dashboard::show).with("status", message.to_string()));
    let Some(state) = state.filter(|state| answer.get("state") == Some(state)) else {
        return done("Steam was not linked: please try again.");
    };
    let Some(steam_id) = verified(&answer, &state).await? else {
        return done("Steam was not linked: the sign-in could not be verified.");
    };

    let user_id = user.id as i64;
    let linked = db::query!(
        "UPDATE users SET steam_id = {steam_id} WHERE id = {user_id}
         AND NOT EXISTS (SELECT 1 FROM users WHERE steam_id = {steam_id} AND id <> {user_id})"
    )
    .update()
    .await?;
    if linked == 0 {
        return done("That Steam account is linked to another website account.");
    }
    let (name, avatar) = profile(&steam_id).await;
    db::query!("UPDATE users SET steam_name = {name}, steam_avatar = {avatar} WHERE id = {user_id}")
        .update()
        .await?;

    done("Steam is linked.")
}

pub async fn unlink(user: Authenticated<User>) -> laravel::Result<Redirect> {
    let user_id = user.id as i64;
    db::query!("UPDATE users SET steam_id = NULL, steam_name = NULL, steam_avatar = NULL WHERE id = {user_id}")
        .update()
        .await?;

    Ok(redirect!(dashboard::show).with("status", "Steam is unlinked."))
}
