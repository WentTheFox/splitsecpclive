use app::models::User;
use laravel::db;
use laravel::http::client;
use laravel::testing::prelude::*;

const ID: &str = "76561190000000000";

async fn steam_id_of(user: &User) -> laravel::Result<Option<String>> {
    let id = user.id as i64;
    let found = db::query!("SELECT steam_id FROM users WHERE id = {id} AND steam_id IS NOT NULL")
        .scalar::<String>()
        .await?;
    Ok(found)
}

/// Starts linking and comes back as Steam would, returning what Steam was asked.
async fn link(app: &Application, user: &User, verdict: &'static str) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "steamcommunity.com/profiles/*",
            client::response().body(
                "<profile><steamID><![CDATA[Fox]]></steamID>                 <avatarMedium><![CDATA[https://avatars.steamstatic.com/a_medium.jpg]]></avatarMedium></profile>",
            ),
        )
        .with(
        "steamcommunity.com/openid/*",
        client::response().body(format!("ns:http://specs.openid.net/auth/2.0\n{verdict}\n")),
    );
    let start = app.get("/steam/redirect").acting_as(user).await;
    let location = start.header("location").expect("a redirect").to_string();
    assert!(
        location.starts_with("https://steamcommunity.com/openid/login?"),
        "{location}"
    );
    // return_to is percent-encoded in the address; its state follows "state%3D".
    let state = &location.split("state%3D").nth(1).expect("a state")[..32];
    let return_to = format!(
        "{}/steam/callback?state={state}",
        laravel::config().app.url.trim_end_matches('/')
    );
    let claimed = format!("https://steamcommunity.com/openid/id/{ID}");
    let query = serde_urlencoded::to_string([
        ("state", state),
        ("openid.mode", "id_res"),
        ("openid.op_endpoint", "https://steamcommunity.com/openid/login"),
        ("openid.claimed_id", &claimed),
        ("openid.identity", &claimed),
        ("openid.return_to", &return_to),
        ("openid.response_nonce", "2026-12-03T00:00:00Zx"),
        ("openid.assoc_handle", "1"),
        (
            "openid.signed",
            "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle",
        ),
        ("openid.sig", "c2ln"),
    ])?;
    app.get(format!("/steam/callback?{query}"))
        .with_cookies_from(&start)
        .acting_as(user)
        .await
        .assert_redirect_to("/dashboard");
    // The profile is read only once the link is made.
    let linked = verdict == "is_valid:true" && steam_id_of(user).await?.is_some();
    http.assert_sent_count(if linked { 2 } else { 1 });
    Ok(())
}

#[laravel::test]
async fn steam_is_linked_only_when_steam_confirms(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    link(&app, &user, "is_valid:false").await?;
    assert_eq!(steam_id_of(&user).await?, None);

    link(&app, &user, "is_valid:true").await?;
    assert_eq!(steam_id_of(&user).await?, Some(ID.to_string()));
    let id = user.id as i64;
    let name = db::query!("SELECT steam_name FROM users WHERE id = {id}")
        .scalar::<String>()
        .await?;
    assert_eq!(name.as_deref(), Some("Fox"));

    let other = User::factory().create().await?;
    link(&app, &other, "is_valid:true").await?;
    assert_eq!(steam_id_of(&other).await?, None);

    Ok(())
}

#[laravel::test]
async fn an_answer_nobody_asked_for_is_ignored(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake();

    app.get("/steam/callback?state=forged&openid.mode=id_res")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");
    http.assert_sent_count(0);
    assert_eq!(steam_id_of(&user).await?, None);

    Ok(())
}
