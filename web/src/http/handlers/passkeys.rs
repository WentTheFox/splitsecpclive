//! Passkeys (WebAuthn). A passkey signs in by itself: user verification (a PIN
//! or biometric) is required, so no authenticator code is asked for as well.
//!
//! The challenge in progress is kept in the session, which must therefore stay
//! on the server (`SESSION_DRIVER=database`), and is taken out when answered.

use laravel::auth::{Auth, Authenticated};
use laravel::db;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};
use webauthn_rs::prelude::*;

use crate::http::handlers::{dashboard, two_factor};
use crate::models::User;

const REGISTERING: &str = "passkey_registration";
const SIGNING_IN: &str = "passkey_authentication";
const MAX_PASSKEYS: usize = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct StartRegistration {
    #[validate(required, current_password)]
    password: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Register {
    #[validate(required, max_length(60))]
    name: String,
    /// What the browser's `credentials.create` returned, as JSON.
    #[validate(required, max_length(20000))]
    credential: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Remove {
    #[validate(required)]
    id: i64,
    #[validate(required, current_password)]
    password: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    /// What the browser's `credentials.get` returned, as JSON.
    #[validate(required, max_length(20000))]
    credential: String,
    #[serde(default)]
    remember: bool,
}

#[derive(db::FromRow, serde::Serialize)]
pub struct Listed {
    id: i64,
    name: String,
    created: String,
}

#[derive(db::FromRow)]
struct Stored {
    id: i64,
    credential: String,
}

/// Passkeys are bound to the host in `APP_URL`.
fn webauthn() -> laravel::Result<Webauthn> {
    let app = &laravel::config().app;
    let origin = Url::parse(&app.url).map_err(std::io::Error::other)?;
    let host = origin
        .host_str()
        .ok_or_else(|| std::io::Error::other("APP_URL has no host"))?
        .to_string();
    let webauthn = WebauthnBuilder::new(&host, &origin)
        .and_then(|builder| builder.rp_name(&app.name).build())
        .map_err(std::io::Error::other)?;
    Ok(webauthn)
}

pub async fn listed(user_id: i64) -> laravel::Result<Vec<Listed>> {
    let passkeys = db::query!(
        "SELECT id, name, to_char(created_at, 'YYYY-MM-DD') AS created
         FROM passkeys WHERE user_id = {user_id} ORDER BY id"
    )
    .select_as::<Listed>()
    .await?;
    Ok(passkeys)
}

async fn stored(user_id: i64) -> laravel::Result<Vec<(i64, Passkey)>> {
    let rows = db::query!("SELECT id, credential FROM passkeys WHERE user_id = {user_id}")
        .select_as::<Stored>()
        .await?;
    rows.into_iter()
        .map(|row| Ok((row.id, serde_json::from_str(&row.credential)?)))
        .collect()
}

async fn handle_of(user_id: i64) -> laravel::Result<Uuid> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("the OS random generator failed");
    let fresh = uuid::Builder::from_random_bytes(bytes).into_uuid().to_string();
    db::query!("UPDATE users SET webauthn_id = {fresh} WHERE id = {user_id} AND webauthn_id IS NULL")
        .update()
        .await?;
    let handle = db::query!("SELECT webauthn_id FROM users WHERE id = {user_id}")
        .scalar::<String>()
        .await?
        .ok_or_else(|| std::io::Error::other("the signed-in user is gone"))?;
    Ok(Uuid::parse_str(&handle).map_err(std::io::Error::other)?)
}

pub async fn registration_options(
    user: Authenticated<User>,
    session: Session,
    _form: ValidRequest<StartRegistration>,
) -> laravel::Result<Response> {
    let user_id = user.id as i64;
    let existing = stored(user_id).await?;
    if existing.len() >= MAX_PASSKEYS {
        invalid!(password => "You already have the most passkeys one account may hold.");
    }
    let known = existing.iter().map(|(_, key)| key.cred_id().clone()).collect();
    let (options, state) = webauthn()?
        .start_passkey_registration(handle_of(user_id).await?, &user.email, &user.name, Some(known))
        .map_err(std::io::Error::other)?;
    session.put(REGISTERING, serde_json::to_string(&state)?);
    // Signing in asks for no account name, so the passkey has to remember it;
    // the library does not ask for that.
    let mut options = serde_json::to_value(options)?;
    options["publicKey"]["authenticatorSelection"]["residentKey"] = "required".into();
    options["publicKey"]["authenticatorSelection"]["requireResidentKey"] = true.into();

    Ok(Json(options).into_response())
}

pub async fn register(
    user: Authenticated<User>,
    session: Session,
    form: ValidRequest<Register>,
) -> laravel::Result<Redirect> {
    const FAILED: &str = "The passkey could not be added. Please try again.";
    let Some(state) = session.pull::<String>(REGISTERING) else {
        invalid!(name => FAILED);
    };
    let state: PasskeyRegistration = serde_json::from_str(&state)?;
    let Ok(credential) = serde_json::from_str::<RegisterPublicKeyCredential>(&form.credential) else {
        invalid!(name => FAILED);
    };
    let Ok(passkey) = webauthn()?.finish_passkey_registration(&credential, &state) else {
        invalid!(name => FAILED);
    };

    let user_id = user.id as i64;
    let name = form.name.clone();
    let id: String = passkey.cred_id().iter().map(|b| format!("{b:02x}")).collect();
    let json = serde_json::to_string(&passkey)?;
    let added = db::query!(
        "INSERT INTO passkeys (user_id, name, credential_id, credential)
         SELECT {user_id}, {name}, {id}, {json}
         WHERE NOT EXISTS (SELECT 1 FROM passkeys WHERE credential_id = {id})"
    )
    .update()
    .await?;
    if added == 0 {
        invalid!(name => "That passkey is already registered.");
    }

    Ok(redirect!(two_factor::show).with("status", "The passkey was added."))
}

pub async fn remove(user: Authenticated<User>, form: ValidRequest<Remove>) -> laravel::Result<Redirect> {
    let user_id = user.id as i64;
    let id = form.id;
    db::query!("DELETE FROM passkeys WHERE id = {id} AND user_id = {user_id}")
        .update()
        .await?;

    Ok(redirect!(two_factor::show).with("status", "The passkey was removed."))
}

pub async fn sign_in_options(session: Session) -> laravel::Result<Response> {
    let (options, state) = webauthn()?
        .start_discoverable_authentication()
        .map_err(std::io::Error::other)?;
    session.put(SIGNING_IN, serde_json::to_string(&state)?);
    // The method asks for the browser's autofill; we ask outright, from a button.
    let mut options = serde_json::to_value(options)?;
    if let Some(options) = options.as_object_mut() {
        options.remove("mediation");
    }

    Ok(Json(options).into_response())
}

/// The user a sign-in answer proves, updating that passkey's counter.
async fn verified(state: &str, answer: &str) -> laravel::Result<Option<User>> {
    let state: DiscoverableAuthentication = serde_json::from_str(state)?;
    let Ok(credential) = serde_json::from_str::<PublicKeyCredential>(answer) else {
        return Ok(None);
    };
    let webauthn = webauthn()?;
    let Ok((handle, credential_id)) = webauthn.identify_discoverable_authentication(&credential) else {
        return Ok(None);
    };
    let handle = handle.to_string();
    let Some(user_id) = db::query!("SELECT id FROM users WHERE webauthn_id = {handle}")
        .scalar::<i64>()
        .await?
    else {
        return Ok(None);
    };
    let passkeys = stored(user_id).await?;
    let Some((id, mut passkey)) = passkeys
        .into_iter()
        .find(|(_, key)| &key.cred_id()[..] == credential_id)
    else {
        return Ok(None);
    };
    let key = DiscoverableKey::from(&passkey);
    let Ok(result) = webauthn.finish_discoverable_authentication_v2(&credential, state, &key) else {
        return Ok(None);
    };
    if passkey.update_credential(&result) == Some(true) {
        let json = serde_json::to_string(&passkey)?;
        db::query!("UPDATE passkeys SET credential = {json} WHERE id = {id}")
            .update()
            .await?;
    }

    let user = User::find(user_id as u64).await?;
    Ok(user)
}
pub async fn sign_in(auth: Auth<User>, session: Session, form: ValidRequest<SignIn>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(10);
    let key = format!("passkey:{}", form.request().ip());
    rate_limit::check(&key, limit).await??;
    rate_limit::hit(&key, limit).await?;

    let user = match session.pull::<String>(SIGNING_IN) {
        Some(state) => verified(&state, &form.credential).await?,
        None => None,
    };
    let Some(user) = user else {
        invalid!(email => "That passkey did not sign you in.");
    };
    rate_limit::clear(&key).await?;
    auth.login(&user).remember(form.remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
