//! The public statistics page: totals only, no names.

use laravel::db;
use laravel::inertia::{self, Page, props};

#[derive(db::FromRow, serde::Serialize)]
struct Now {
    players: i32,
    lobbies: i32,
    #[serde(rename = "lobbyPlayers")]
    lobby_players: i32,
}

#[derive(db::FromRow, serde::Serialize)]
struct Day {
    day: String,
    players: i64,
    #[serde(rename = "peakPlayers")]
    peak_players: i32,
    #[serde(rename = "signIns")]
    sign_ins: i32,
    lobbies: i32,
    #[serde(rename = "newAccounts")]
    new_accounts: i64,
}

pub async fn show() -> laravel::Result<Page> {
    let now = db::query!("SELECT players, lobbies, lobby_players FROM server_now")
        .select_as::<Now>()
        .await?
        .into_iter()
        .next();
    let days = db::query!(
        "SELECT to_char(d.day, 'YYYY-MM-DD') AS day,
                (SELECT count(DISTINCT coalesce(a.user_id, -p.pid::bigint))
                 FROM daily_players p LEFT JOIN accounts a ON a.pid = p.pid
                 WHERE p.day = d.day::date) AS players,
                coalesce(s.peak_players, 0) AS peak_players,
                coalesce(s.sign_ins, 0) AS sign_ins,
                coalesce(s.lobbies, 0) AS lobbies,
                (SELECT count(*) FROM accounts a WHERE a.created_at::date = d.day::date) AS new_accounts
         FROM generate_series(CURRENT_DATE - 29, CURRENT_DATE, interval '1 day') AS d(day)
         LEFT JOIN daily_stats s ON s.day = d.day::date
         ORDER BY d.day DESC"
    )
    .select_as::<Day>()
    .await?;

    Ok(inertia::render("Statistics", props! { now, days }))
}
