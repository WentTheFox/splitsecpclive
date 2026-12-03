use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/").await.assert_ok();
}

#[laravel::test]
async fn the_welcome_page_knows_who_is_signed_in(app: Application) -> laravel::Result<()> {
    app.get("/").await.assert_see(r#""signedIn":false"#);
    let user = User::factory().create().await?;
    app.get("/").acting_as(&user).await.assert_see(r#""signedIn":true"#);
    Ok(())
}

#[laravel::test]
async fn links_to_the_site_get_a_picture_with_a_full_address(app: Application) {
    let page = app.get("/").await.text();
    let content = page
        .split_once(r#"<meta property="og:image" content=""#)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(content, _)| content.replace("&#x2f;", "/"))
        .expect("an og:image tag");
    assert_eq!(content, format!("{}/og-image.jpg", laravel::config().app.url));
}
