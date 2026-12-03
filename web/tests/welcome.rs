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
