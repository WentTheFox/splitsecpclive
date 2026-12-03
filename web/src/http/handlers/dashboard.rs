//! A user's game accounts: creating one, claiming one made from inside the
//! game, and getting a new password for it.

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::back_on_air;
use crate::game;
use crate::models::User;

/// How many game accounts one user may hold.
const MAX_ACCOUNTS: i64 = 5;

#[derive(db::FromRow, serde::Serialize)]
struct GameAccount {
    pid: i32,
    username: String,
}

/// Someone one of the user's game accounts has blocked.
#[derive(db::FromRow, serde::Serialize)]
struct Block {
    pid: i32,
    blocked_pid: i32,
    account: String,
    blocked: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Unblock {
    pid: i32,
    blocked_pid: i32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewAccount {
    #[validate(required)]
    username: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Claim {
    #[validate(required, max_length(64))]
    username: String,
    #[validate(required, max_length(16))]
    game_password: String,
}

/// What the browser derived from a Back on Air key file.
#[laravel::input]
#[validate(authenticated)]
pub struct ClaimKey {
    #[validate(required, max_length(4))]
    tag: String,
    #[validate(required, max_length(24))]
    password: String,
    /// The account name on Back on Air, asked about when none here matches.
    #[validate(max_length(16))]
    username: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Reset {
    pid: i32,
}

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let user_id = user.id as i64;
    let accounts = db::query!("SELECT pid, username FROM accounts WHERE user_id = {user_id} ORDER BY pid")
        .select_as::<GameAccount>()
        .await?;

    let blocks = db::query!(
        "SELECT blocks.pid, blocks.blocked_pid, mine.username AS account, other.username AS blocked
         FROM blocks
         JOIN accounts AS mine ON mine.pid = blocks.pid
         JOIN accounts AS other ON other.pid = blocks.blocked_pid
         WHERE mine.user_id = {user_id}
         ORDER BY mine.username, other.username"
    )
    .select_as::<Block>()
    .await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            accounts,
            blocks,
            steamId => user.steam_id.clone(),
            steamName => user.steam_name.clone(),
            steamAvatar => user.steam_avatar.clone(),
            backOnAir => back_on_air::server().is_some(),
        },
    ))
}

/// Lifts a block one of the user's accounts made. The game server hears of it
/// from the database.
pub async fn unblock(user: Authenticated<User>, Valid(form): Valid<Unblock>) -> laravel::Result<Redirect> {
    let (user_id, pid, blocked_pid) = (user.id as i64, form.pid, form.blocked_pid);
    let lifted = db::query!(
        "DELETE FROM blocks WHERE pid = {pid} AND blocked_pid = {blocked_pid}
         AND pid IN (SELECT pid FROM accounts WHERE user_id = {user_id})"
    )
    .delete()
    .await?;
    if lifted == 0 {
        laravel::abort!(404);
    }

    Ok(redirect!(show).with("status", "Unblocked."))
}

/// Derives a game key away from the async workers: it takes 65,000 hashes.
async fn key_for(password: String, pid: i32) -> laravel::Result<Vec<u8>> {
    let pid = pid.unsigned_abs();
    Ok(tokio::task::spawn_blocking(move || game::derive_key(&password, pid).to_vec()).await?)
}

async fn owned(user_id: i64) -> laravel::Result<i64> {
    Ok(db::query!("SELECT COUNT(*) FROM accounts WHERE user_id = {user_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

/// The password is shown once, on the next page, and not stored.
fn show_password(username: &str, password: String) -> Redirect {
    redirect!(show)
        .with("game_account", username.to_string())
        .with("game_password", password)
}

pub async fn create(user: Authenticated<User>, Valid(form): Valid<NewAccount>) -> laravel::Result<Redirect> {
    let (user_id, username) = (user.id as i64, form.username);
    if !game::valid_name(&username) {
        invalid!(username => "Use 1 to 16 letters, digits, spaces, dashes or underscores.");
    }
    if owned(user_id).await? >= MAX_ACCOUNTS {
        invalid!(username => "You already have the most game accounts one user may hold.");
    }
    // Names differing only in case count as the same, as on the game server.
    let taken = db::query!("SELECT 1 FROM accounts WHERE lower(username) = lower({username})")
        .scalar::<i32>()
        .await?;
    if taken.is_some() {
        invalid!(username => "That name is taken.");
    }

    let pid = db::query!("SELECT nextval('account_pid')::integer")
        .scalar::<i32>()
        .await?
        .expect("a sequence always has a next value");
    let password = game::generate_password();
    let key = key_for(password.clone(), pid).await?;
    db::query!(
        "INSERT INTO accounts (pid, username, kerberos_key, user_id)
         VALUES ({pid}, {username}, {key}, {user_id})"
    )
    .insert()
    .await?;

    Ok(show_password(&username, password))
}

/// Claiming is guessing a game password, so it is limited per user and address.
async fn limit_claims(user_id: i64, ip: &str) -> laravel::Result<()> {
    let limit = Limit::per_minute(5);
    for key in [format!("claim:user:{user_id}"), format!("claim:ip:{ip}")] {
        rate_limit::check(&key, limit).await??;
        rate_limit::hit(&key, limit).await?;
    }
    Ok(())
}

/// Links an account made from inside the game, proven by its game password.
pub async fn claim(user: Authenticated<User>, claim: ValidRequest<Claim>) -> laravel::Result<Redirect> {
    let user_id = user.id as i64;
    limit_claims(user_id, &claim.request().ip().to_string()).await?;
    if owned(user_id).await? >= MAX_ACCOUNTS {
        invalid!(username => "You already have the most game accounts one user may hold.");
    }

    let username = claim.username.clone();
    let password = claim.game_password.clone();
    let found = db::query!("SELECT pid FROM accounts WHERE username = {username} AND user_id IS NULL")
        .scalar::<i32>()
        .await?;

    // One message for every failure, so it does not tell which names exist.
    const REFUSED: &str = "No unclaimed game account has that name and password.";
    let Some(pid) = found else {
        invalid!(username => REFUSED);
    };
    let key = key_for(password, pid).await?;
    let linked = db::query!(
        "UPDATE accounts SET user_id = {user_id}
         WHERE pid = {pid} AND kerberos_key = {key} AND user_id IS NULL"
    )
    .update()
    .await?;
    if linked == 0 {
        invalid!(username => REFUSED);
    }

    Ok(redirect!(show).with("status", format!("{username} is now linked to you.")))
}

/// Links the account Back on Air made: its name ends in the tag (it may have
/// been renamed since), and its password is the derived one.
pub async fn claim_by_key(user: Authenticated<User>, claim: ValidRequest<ClaimKey>) -> laravel::Result<Redirect> {
    let user_id = user.id as i64;
    limit_claims(user_id, &claim.request().ip().to_string()).await?;
    if owned(user_id).await? >= MAX_ACCOUNTS {
        invalid!(tag => "You already have the most game accounts one user may hold.");
    }

    let tag = claim.tag.clone();
    // Tags are three of 32 characters, so only a few accounts can share one.
    let candidates =
        db::query!("SELECT pid, username FROM accounts WHERE right(username, 4) = {tag} AND user_id IS NULL LIMIT 5")
            .select_as::<GameAccount>()
            .await?;
    for account in candidates {
        let pid = account.pid;
        let key = key_for(claim.password.clone(), pid).await?;
        let linked = db::query!(
            "UPDATE accounts SET user_id = {user_id}
             WHERE pid = {pid} AND kerberos_key = {key} AND user_id IS NULL"
        )
        .update()
        .await?;
        if linked == 1 {
            let username = account.username;
            return Ok(redirect!(show).with("status", format!("{username} is now linked to you.")));
        }
    }

    if let (Some(server), Some(username)) = (back_on_air::server(), claim.username.clone())
        && !username.is_empty()
    {
        return reserve(user_id, &server, username, &claim.tag, claim.password.clone()).await;
    }

    invalid!(tag => "No unclaimed game account belongs to that key file and Steam account.");
}

/// Names Back on Air makes: its patch allows dots, which ours do not.
fn their_name(name: &str, tag: &str) -> bool {
    name.ends_with(tag) && game::valid_name(&name.replace('.', "x"))
}

/// Makes the account here that a player already has on the other server, with
/// the name and password it has there, so that nobody else takes the name.
async fn reserve(
    user_id: i64,
    server: &str,
    username: String,
    tag: &str,
    password: String,
) -> laravel::Result<Redirect> {
    if !their_name(&username, tag) {
        invalid!(tag => format!("The name must end in {tag}, as your key file's account does."));
    }
    let taken = db::query!("SELECT 1 FROM accounts WHERE lower(username) = lower({username})")
        .scalar::<i32>()
        .await?;
    if taken.is_some() {
        invalid!(tag => "That name is taken here.");
    }

    let (asked, name, secret) = (server.to_string(), username.clone(), password.clone());
    match tokio::task::spawn_blocking(move || back_on_air::knows(&asked, &name, &secret)).await? {
        Ok(true) => {}
        Ok(false) => invalid!(tag => "Back on Air has no account of that name for that key file and Steam account."),
        Err(error) => {
            tracing::warn!("Asking Back on Air failed: {error}");
            invalid!(tag => "Back on Air could not be reached. Please try again later.");
        }
    }

    let pid = db::query!("SELECT nextval('account_pid')::integer")
        .scalar::<i32>()
        .await?
        .expect("a sequence always has a next value");
    let key = key_for(password, pid).await?;
    db::query!(
        "INSERT INTO accounts (pid, username, kerberos_key, user_id)
         VALUES ({pid}, {username}, {key}, {user_id})"
    )
    .insert()
    .await?;

    Ok(redirect!(show).with("status", format!("{username} is now reserved and linked to you.")))
}

pub async fn reset_password(user: Authenticated<User>, Valid(form): Valid<Reset>) -> laravel::Result<Redirect> {
    let (user_id, pid) = (user.id as i64, form.pid);
    let username = db::query!("SELECT username FROM accounts WHERE pid = {pid} AND user_id = {user_id}")
        .scalar::<String>()
        .await?;
    let Some(username) = username else {
        laravel::abort!(404);
    };

    let password = game::generate_password();
    let key = key_for(password.clone(), pid).await?;
    db::query!("UPDATE accounts SET kerberos_key = {key} WHERE pid = {pid} AND user_id = {user_id}")
        .update()
        .await?;
    // The game server ends whatever is signed in with the old password.
    let changed = pid.to_string();
    db::query!("SELECT pg_notify('passwords', {changed})")
        .statement()
        .await?;

    Ok(show_password(&username, password))
}
