use std::time::{SystemTime, UNIX_EPOCH};

use app::models::User;
use laravel::testing::prelude::*;
use laravel::{crypt, db};
use totp_rs::{Builder, Secret};

async fn text_of(user: &User, column: &str) -> laravel::Result<String> {
    let id = user.id as i64;
    let query = match column {
        "secret" => db::query!("SELECT totp_secret FROM users WHERE id = {id}"),
        _ => db::query!("SELECT totp_recovery FROM users WHERE id = {id}"),
    };
    Ok(query.scalar::<String>().await?.expect("a value"))
}

/// What the authenticator app would show.
async fn code(user: &User) -> laravel::Result<String> {
    let secret = crypt::decrypt_string(&text_of(user, "secret").await?)?;
    let totp = Builder::new()
        .with_secret(Secret::try_from_base32(secret).expect("base32"))
        .with_account_name("test")
        .build()
        .expect("a TOTP");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    Ok(totp.generate(now).to_string())
}

#[laravel::test]
async fn once_on_the_password_alone_does_not_sign_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/security/two-factor")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/security");
    app.get("/security")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("secret");
    let first = code(&user).await?;
    app.post("/security/two-factor/confirm")
        .acting_as(&user)
        .form([("code", first.as_str())])
        .await
        .assert_redirect_to("/security");
    assert_eq!(text_of(&user, "recovery").await?.split(' ').count(), 8);

    let signed_in = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    signed_in.assert_redirect_to("/two-factor").assert_guest();

    // The code that turned it on does not work a second time.
    app.post("/two-factor")
        .with_cookies_from(&signed_in)
        .form([("code", first.as_str())])
        .await
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_works_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let id = user.id as i64;
    let secret = crypt::encrypt_string(&Secret::generate().to_base32())?;
    db::query!("UPDATE users SET totp_secret = {secret}, totp_enabled = true WHERE id = {id}")
        .update()
        .await?;
    let hash = {
        use sha2::{Digest, Sha256};
        Sha256::digest("abcde12345")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    db::query!("UPDATE users SET totp_recovery = {hash} WHERE id = {id}")
        .update()
        .await?;

    let sign_in = || {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "password")])
    };
    let pending = sign_in().await;
    app.post("/two-factor")
        .with_cookies_from(&pending)
        .form([("code", "ABCDE-12345")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    assert_eq!(text_of(&user, "recovery").await?, "");

    let again = sign_in().await;
    app.post("/two-factor")
        .with_cookies_from(&again)
        .form([("code", "abcde-12345")])
        .await
        .assert_guest();

    Ok(())
}
