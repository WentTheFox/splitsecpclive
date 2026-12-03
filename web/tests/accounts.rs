use app::models::User;
use laravel::db;
use laravel::testing::prelude::*;

async fn key_of(username: &str) -> laravel::Result<(i32, Vec<u8>)> {
    let pid = db::query!("SELECT pid FROM accounts WHERE username = {username}")
        .scalar::<i32>()
        .await?
        .expect("the account");
    let key = db::query!("SELECT kerberos_key FROM accounts WHERE pid = {pid}")
        .scalar::<Vec<u8>>()
        .await?
        .expect("its key");
    Ok((pid, key))
}

async fn owner_of(username: &str) -> laravel::Result<Option<i64>> {
    let owner = db::query!("SELECT user_id FROM accounts WHERE username = {username} AND user_id IS NOT NULL")
        .scalar::<i64>()
        .await?;
    Ok(owner)
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_user_can_register(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Racer"),
            ("email", "racer@example.com"),
            ("password", "a long enough password"),
            ("password_confirmation", "a long enough password"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn a_game_account_can_be_created_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/game-accounts")
        .acting_as(&user)
        .form([("username", "Racer")])
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(owner_of("Racer").await?, Some(user.id as i64));

    app.post("/game-accounts")
        .acting_as(&user)
        .form([("username", "RACER")])
        .await;
    let count = db::query!("SELECT COUNT(*) FROM accounts").scalar::<i64>().await?;
    assert_eq!(count, Some(1));

    Ok(())
}

#[laravel::test]
async fn claiming_needs_the_game_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let key = app::game::derive_key("secret", 5000).to_vec();
    db::query!("INSERT INTO accounts (pid, username, kerberos_key) VALUES (5000, 'Old', {key})")
        .insert()
        .await?;

    app.post("/game-accounts/claim")
        .acting_as(&user)
        .form([("username", "Old"), ("game_password", "wrong")])
        .await;
    assert_eq!(owner_of("Old").await?, None);

    app.post("/game-accounts/claim")
        .acting_as(&user)
        .form([("username", "Old"), ("game_password", "secret")])
        .await;
    assert_eq!(owner_of("Old").await?, Some(user.id as i64));

    Ok(())
}

#[laravel::test]
async fn only_the_owner_gets_a_new_game_password(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    app.post("/game-accounts")
        .acting_as(&owner)
        .form([("username", "Mine")])
        .await;
    let (pid, before) = key_of("Mine").await?;
    let pid = pid.to_string();

    app.post("/game-accounts/password")
        .acting_as(&other)
        .form([("pid", pid.as_str())])
        .await
        .assert_not_found();
    assert_eq!(key_of("Mine").await?.1, before);

    app.post("/game-accounts/password")
        .acting_as(&owner)
        .form([("pid", pid.as_str())])
        .await
        .assert_redirect_to("/dashboard");
    assert_ne!(key_of("Mine").await?.1, before);

    Ok(())
}

#[laravel::test]
async fn only_the_one_who_blocked_can_lift_it(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    for (user, name) in [(&owner, "Mine"), (&other, "Theirs")] {
        app.post("/game-accounts")
            .acting_as(user)
            .form([("username", name)])
            .await;
    }
    let (pid, blocked) = (key_of("Mine").await?.0, key_of("Theirs").await?.0);
    db::query!("INSERT INTO blocks (pid, blocked_pid) VALUES ({pid}, {blocked})")
        .insert()
        .await?;
    let form = [("pid", pid.to_string()), ("blocked_pid", blocked.to_string())];
    let left = || async { db::query!("SELECT COUNT(*) FROM blocks").scalar::<i64>().await };

    app.get("/dashboard").acting_as(&owner).await.assert_ok();
    app.post("/blocks/lift")
        .acting_as(&other)
        .form(form.clone())
        .await
        .assert_not_found();
    assert_eq!(left().await?, Some(1));

    app.post("/blocks/lift")
        .acting_as(&owner)
        .form(form)
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(left().await?, Some(0));

    Ok(())
}

#[laravel::test]
async fn a_back_on_air_account_is_found_by_its_tag(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let password = "abcdefghijkmnpqrstuvwxyz";
    let key = app::game::derive_key(password, 5001).to_vec();
    db::query!("INSERT INTO accounts (pid, username, kerberos_key) VALUES (5001, 'Renamed-Q7Z', {key})")
        .insert()
        .await?;

    app.post("/game-accounts/claim-key")
        .acting_as(&user)
        .form([("tag", "-Q7Z"), ("password", "zzzzzzzzzzzzzzzzzzzzzzzz")])
        .await;
    assert_eq!(owner_of("Renamed-Q7Z").await?, None);

    app.post("/game-accounts/claim-key")
        .acting_as(&user)
        .form([("tag", "-Q7Z"), ("password", password)])
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(owner_of("Renamed-Q7Z").await?, Some(user.id as i64));

    Ok(())
}

/// Needs a game server holding what `asks_a_running_server` in `src/back_on_air.rs`
/// expects, named by `BACK_ON_AIR_SERVER`.
#[laravel::test]
#[ignore = "needs a running game server"]
async fn a_back_on_air_account_elsewhere_can_be_reserved(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let password = "abcdefghijkmnpqrstuvwxyz";
    let claim = async |name: &str, password: &str| {
        app.post("/game-accounts/claim-key")
            .acting_as(&user)
            .form([("tag", "-ABC"), ("password", password), ("username", name)])
            .await;
        owner_of(name).await
    };

    assert_eq!(claim("Tester-ABC", "zzzzzzzzzzzzzzzzzzzzzzzz").await?, None);
    // A name without the key file's tag is not even asked about.
    assert_eq!(claim("Tester", password).await?, None);
    assert_eq!(claim("Tester-ABC", password).await?, Some(user.id as i64));

    Ok(())
}
