use laravel::db;
use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_may_see_the_statistics(app: Application) -> laravel::Result<()> {
    db::query!("INSERT INTO daily_stats (day, peak_players, lobbies, sign_ins) VALUES (CURRENT_DATE, 4, 2, 9)")
        .insert()
        .await?;

    app.get("/statistics").await.assert_ok().assert_see("peakPlayers");

    Ok(())
}
