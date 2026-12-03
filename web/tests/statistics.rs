use app::models::User;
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

#[laravel::test]
async fn one_persons_game_accounts_count_as_one_player(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let id = user.id as i64;
    for (pid, name) in [(5001, "one"), (5002, "two")] {
        db::query!("INSERT INTO accounts (pid, username, kerberos_key, user_id) VALUES ({pid}, {name}, '', {id})")
            .insert()
            .await?;
    }
    for pid in [5001, 5002, 5003] {
        db::query!("INSERT INTO daily_players (day, pid) VALUES (CURRENT_DATE, {pid})")
            .insert()
            .await?;
    }

    app.get("/statistics").await.assert_see(r#""players":2"#);

    Ok(())
}
