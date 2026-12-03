//! A user's game accounts: creating one, claiming one made from inside the
//! game, and getting a new password for it. The game server owns the accounts;
//! this talks to its API.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::back_on_air;
use crate::game;
use crate::game_api::{self, Error};
use crate::models::User;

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

/// A failure the website may not show the details of.
fn failed(error: Error) -> std::io::Error {
    tracing::warn!("Game API: {}", error.message());
    std::io::Error::other("The game server is unavailable. Please try again later.")
}

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let user_id = user.id as i64;
    let accounts = game_api::accounts(user_id).await.map_err(failed)?;
    let blocks = game_api::blocks(user_id).await.map_err(failed)?;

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
/// at once.
pub async fn unblock(user: Authenticated<User>, Valid(form): Valid<Unblock>) -> laravel::Result<Redirect> {
    match game_api::unblock(user.id as i64, form.pid, form.blocked_pid).await {
        Ok(()) => Ok(redirect!(show).with("status", "Unblocked.")),
        Err(Error::Refused { .. }) => laravel::abort!(404),
        Err(error) => Err(failed(error).into()),
    }
}

/// The password is shown once, on the next page, and not stored.
fn show_password(username: &str, password: String) -> Redirect {
    redirect!(show)
        .with("game_account", username.to_string())
        .with("game_password", password)
}

pub async fn create(user: Authenticated<User>, Valid(form): Valid<NewAccount>) -> laravel::Result<Redirect> {
    let username = form.username;
    if !game::valid_name(&username) {
        invalid!(username => "Use 1 to 16 letters, digits, spaces, dashes or underscores.");
    }
    match game_api::create(user.id as i64, username, None).await {
        Ok(created) => Ok(show_password(&created.username, created.password)),
        Err(Error::Refused { message, .. }) => invalid!(username => message),
        Err(error) => Err(failed(error).into()),
    }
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

    // One message for every failure, so it does not tell which names exist.
    const REFUSED: &str = "No unclaimed game account has that name and password.";
    match game_api::claim(user_id, claim.username.clone(), claim.game_password.clone()).await {
        Ok(account) => Ok(redirect!(show).with("status", format!("{} is now linked to you.", account.username))),
        Err(Error::Refused { code, .. }) if code == "too_many" => {
            invalid!(username => "You already have the most game accounts one user may hold.")
        }
        Err(Error::Refused { .. }) => invalid!(username => REFUSED),
        Err(error) => Err(failed(error).into()),
    }
}

/// Links the account Back on Air made: its name ends in the tag (it may have
/// been renamed since), and its password is the derived one.
pub async fn claim_by_key(user: Authenticated<User>, claim: ValidRequest<ClaimKey>) -> laravel::Result<Redirect> {
    let user_id = user.id as i64;
    limit_claims(user_id, &claim.request().ip().to_string()).await?;

    let tag = claim.tag.clone();
    match game_api::claim_key(user_id, tag.clone(), claim.password.clone()).await {
        Ok(account) => {
            return Ok(redirect!(show).with("status", format!("{} is now linked to you.", account.username)));
        }
        // No local account matches; the Back on Air account may still be one.
        Err(Error::Refused { code, .. }) if code == "too_many" => {
            invalid!(tag => "You already have the most game accounts one user may hold.")
        }
        Err(Error::Refused { .. }) => {}
        Err(error) => return Err(failed(error).into()),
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

    let (asked, name, secret) = (server.to_string(), username.clone(), password.clone());
    match tokio::task::spawn_blocking(move || back_on_air::knows(&asked, &name, &secret)).await? {
        Ok(true) => {}
        Ok(false) => invalid!(tag => "Back on Air has no account of that name for that key file and Steam account."),
        Err(error) => {
            tracing::warn!("Asking Back on Air failed: {error}");
            invalid!(tag => "Back on Air could not be reached. Please try again later.");
        }
    }

    match game_api::create(user_id, username.clone(), Some(password)).await {
        Ok(created) => Ok(redirect!(show).with(
            "status",
            format!("{} is now reserved and linked to you.", created.username),
        )),
        Err(Error::Refused { message, .. }) => invalid!(tag => message),
        Err(error) => Err(failed(error).into()),
    }
}

pub async fn reset_password(user: Authenticated<User>, Valid(form): Valid<Reset>) -> laravel::Result<Redirect> {
    match game_api::reset_password(user.id as i64, form.pid, None).await {
        Ok(password) => Ok(show_password(&password.username, password.password)),
        Err(Error::Refused { .. }) => laravel::abort!(404),
        Err(error) => Err(failed(error).into()),
    }
}
