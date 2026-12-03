//! A whole registration and sign-in against a software authenticator.

use app::models::User;
use laravel::db;
use laravel::testing::prelude::*;
use webauthn_authenticator_rs::prelude::WebauthnAuthenticator;
use webauthn_authenticator_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse, Url};
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

fn origin() -> Url {
    Url::parse(&laravel::config().app.url).expect("APP_URL")
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut block = [0; 3];
        block[..chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes([0, block[0], block[1], block[2]]);
        for i in 0..chunk.len() + 1 {
            out.push(char::from(ALPHABET[(bits >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

#[laravel::test]
async fn a_passkey_signs_in_by_itself(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut authenticator = SoftPasskey::new(true);

    let options = app
        .post("/passkeys/options")
        .acting_as(&user)
        .form([("password", "password")])
        .await;
    options.assert_ok().assert_see(r#""residentKey":"required""#);
    // The software authenticator cannot remember a passkey, so it is not asked to.
    let mut challenge: serde_json::Value = serde_json::from_str(&options.text())?;
    challenge["publicKey"]["authenticatorSelection"]["residentKey"] = "discouraged".into();
    challenge["publicKey"]["authenticatorSelection"]["requireResidentKey"] = false.into();
    let challenge: CreationChallengeResponse = serde_json::from_value(challenge)?;
    let made = authenticator.do_registration(origin(), challenge).expect("a passkey");
    let credential = serde_json::to_string(&made)?;
    app.post("/passkeys")
        .with_cookies_from(&options)
        .acting_as(&user)
        .form([("name", "Test key"), ("credential", credential.as_str())])
        .await
        .assert_redirect_to("/security");
    let id = user.id as i64;
    let count = db::query!("SELECT COUNT(*) FROM passkeys WHERE user_id = {id}")
        .scalar::<i64>()
        .await?;
    assert_eq!(count, Some(1));

    // A second one is a different passkey, not "already registered".
    let options = app
        .post("/passkeys/options")
        .acting_as(&user)
        .form([("password", "password")])
        .await;
    let mut challenge: serde_json::Value = serde_json::from_str(&options.text())?;
    challenge["publicKey"]["authenticatorSelection"]["residentKey"] = "discouraged".into();
    challenge["publicKey"]["authenticatorSelection"]["requireResidentKey"] = false.into();
    let second = SoftPasskey::new(true)
        .do_registration(origin(), serde_json::from_value(challenge)?)
        .expect("another passkey");
    let second = serde_json::to_string(&second)?;
    app.post("/passkeys")
        .with_cookies_from(&options)
        .acting_as(&user)
        .form([("name", "Spare"), ("credential", second.as_str())])
        .await
        .assert_redirect_to("/security");
    let count = db::query!("SELECT COUNT(*) FROM passkeys WHERE user_id = {id}")
        .scalar::<i64>()
        .await?;
    assert_eq!(count, Some(2));

    let options = app.post("/login/passkey/options").await;
    options.assert_ok();
    let mut challenge: RequestChallengeResponse = serde_json::from_str(&options.text())?;
    // The software authenticator cannot discover its own key, so name it, and
    // add the user handle a real one would return.
    challenge
        .public_key
        .allow_credentials
        .push(serde_json::from_value(serde_json::json!({
            "type": "public-key",
            "id": base64url(&made.raw_id[..]),
        }))?);
    let signed = authenticator
        .do_authentication(origin(), challenge)
        .expect("an assertion");
    let handle = db::query!("SELECT webauthn_id FROM users WHERE id = {id}")
        .scalar::<String>()
        .await?
        .expect("a handle");
    let mut answer = serde_json::to_value(&signed)?;
    answer["response"]["userHandle"] = base64url(uuid::Uuid::parse_str(&handle)?.as_bytes()).into();
    let answer = answer.to_string();

    app.post("/login/passkey")
        .with_cookies_from(&options)
        .form([("credential", answer.as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    // The challenge was used up, so the same answer signs nobody in again.
    app.post("/login/passkey")
        .with_cookies_from(&options)
        .form([("credential", answer.as_str())])
        .await
        .assert_guest();

    Ok(())
}
