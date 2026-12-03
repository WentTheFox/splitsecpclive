mod support;

use laravel::testing::prelude::*;
use support::*;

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
    start();
    let user = user().await?;

    app.post("/game-accounts")
        .acting_as(&user)
        .form([("username", "Racer once")])
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(state().owner_of("Racer once"), Some(user.id as i64));

    // Names differing only in case are the same account.
    app.post("/game-accounts")
        .acting_as(&user)
        .form([("username", "RACER ONCE")])
        .await;
    assert_eq!(state().owned(user.id as i64), 1);

    Ok(())
}

#[laravel::test]
async fn claiming_needs_the_game_password(app: Application) -> laravel::Result<()> {
    start();
    let user = user().await?;
    state().add(9000, "Old claim", "secret", None);

    app.post("/game-accounts/claim")
        .acting_as(&user)
        .form([("username", "Old claim"), ("game_password", "wrong")])
        .await;
    assert_eq!(state().owner_of("Old claim"), None);

    app.post("/game-accounts/claim")
        .acting_as(&user)
        .form([("username", "Old claim"), ("game_password", "secret")])
        .await;
    assert_eq!(state().owner_of("Old claim"), Some(user.id as i64));

    Ok(())
}

#[laravel::test]
async fn claiming_when_at_the_account_limit_says_so(app: Application) -> laravel::Result<()> {
    start();
    let user = user().await?;
    for name in ["Limit one", "Limit two", "Limit three", "Limit four", "Limit five"] {
        app.post("/game-accounts")
            .acting_as(&user)
            .form([("username", name)])
            .await;
    }

    app.post("/game-accounts/claim")
        .acting_as(&user)
        .form([("username", "Limit six"), ("game_password", "secret")])
        .await
        .assert_invalid_messages(&[("username", "You already have the most game accounts one user may hold.")]);

    Ok(())
}

#[laravel::test]
async fn only_the_owner_gets_a_new_game_password(app: Application) -> laravel::Result<()> {
    start();
    let owner = user().await?;
    let other = user().await?;
    app.post("/game-accounts")
        .acting_as(&owner)
        .form([("username", "Mine password")])
        .await;
    let pid = state().pid_of("Mine password").expect("the account");
    let before = state().key_of("Mine password").expect("its key");
    let pid = pid.to_string();

    app.post("/game-accounts/password")
        .acting_as(&other)
        .form([("pid", pid.as_str())])
        .await
        .assert_not_found();
    assert_eq!(state().key_of("Mine password"), Some(before.clone()));

    app.post("/game-accounts/password")
        .acting_as(&owner)
        .form([("pid", pid.as_str())])
        .await
        .assert_redirect_to("/dashboard");
    assert_ne!(state().key_of("Mine password"), Some(before));

    Ok(())
}

#[laravel::test]
async fn only_the_one_who_blocked_can_lift_it(app: Application) -> laravel::Result<()> {
    start();
    let owner = user().await?;
    let other = user().await?;
    for (user, name) in [(&owner, "Mine block"), (&other, "Theirs block")] {
        app.post("/game-accounts")
            .acting_as(user)
            .form([("username", name)])
            .await;
    }
    let pid = state().pid_of("Mine block").expect("the blocker");
    let blocked = state().pid_of("Theirs block").expect("the blocked");
    state().block(pid, blocked);
    let form = [("pid", pid.to_string()), ("blocked_pid", blocked.to_string())];

    app.get("/dashboard").acting_as(&owner).await.assert_ok();
    app.post("/blocks/lift")
        .acting_as(&other)
        .form(form.clone())
        .await
        .assert_not_found();
    assert_eq!(state().block_count(), 1);

    app.post("/blocks/lift")
        .acting_as(&owner)
        .form(form)
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(state().block_count(), 0);

    Ok(())
}

#[laravel::test]
async fn a_back_on_air_account_is_found_by_its_tag(app: Application) -> laravel::Result<()> {
    start();
    let user = user().await?;
    let password = "abcdefghijkmnpqrstuvwxyz";
    state().add(9001, "Renamed-Q7Z", password, None);

    app.post("/game-accounts/claim-key")
        .acting_as(&user)
        .form([("tag", "-Q7Z"), ("password", "zzzzzzzzzzzzzzzzzzzzzzzz")])
        .await;
    assert_eq!(state().owner_of("Renamed-Q7Z"), None);

    app.post("/game-accounts/claim-key")
        .acting_as(&user)
        .form([("tag", "-Q7Z"), ("password", password)])
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(state().owner_of("Renamed-Q7Z"), Some(user.id as i64));

    Ok(())
}

/// Needs a game server holding what `asks_a_running_server` in `src/back_on_air.rs`
/// expects, named by `BACK_ON_AIR_SERVER`.
#[laravel::test]
#[ignore = "needs a running game server"]
async fn a_back_on_air_account_elsewhere_can_be_reserved(app: Application) -> laravel::Result<()> {
    start();
    let user = user().await?;
    let password = "abcdefghijkmnpqrstuvwxyz";
    let claim = async |name: &str, password: &str| {
        app.post("/game-accounts/claim-key")
            .acting_as(&user)
            .form([("tag", "-ABC"), ("password", password), ("username", name)])
            .await;
        state().owner_of(name)
    };

    assert_eq!(claim("Tester-ABC", "zzzzzzzzzzzzzzzzzzzzzzzz").await, None);
    // A name without the key file's tag is not even asked about.
    assert_eq!(claim("Tester", password).await, None);
    assert_eq!(claim("Tester-ABC", password).await, Some(user.id as i64));

    Ok(())
}
