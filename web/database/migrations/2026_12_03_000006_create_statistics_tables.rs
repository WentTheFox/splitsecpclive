//! What the game server records for the statistics page. `daily_players` is only
//! there to count each player once a day, and is kept for 30 days.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!(
        "CREATE TABLE server_now (
            id integer PRIMARY KEY CHECK (id = 1),
            players integer NOT NULL,
            lobbies integer NOT NULL,
            lobby_players integer NOT NULL
        )"
    )
    .statement()
    .await?;
    db::query!(
        "CREATE TABLE daily_stats (
            day date PRIMARY KEY,
            peak_players integer NOT NULL DEFAULT 0,
            lobbies integer NOT NULL DEFAULT 0,
            sign_ins integer NOT NULL DEFAULT 0
        )"
    )
    .statement()
    .await?;
    db::query!(
        "CREATE TABLE daily_players (
            day date NOT NULL,
            pid integer NOT NULL,
            PRIMARY KEY (day, pid)
        )"
    )
    .statement()
    .await?;

    Ok(())
}
