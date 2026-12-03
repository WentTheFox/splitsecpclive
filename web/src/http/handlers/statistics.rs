//! The public statistics page: totals only, no names. The game server owns the
//! numbers and serves them over its private API.

use laravel::inertia::{self, Page, props};

use crate::game_api;

#[derive(serde::Serialize)]
struct Now {
    players: i32,
    lobbies: i32,
    #[serde(rename = "lobbyPlayers")]
    lobby_players: i32,
}

#[derive(serde::Serialize)]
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
    let statistics = game_api::statistics().await.map_err(|error| {
        tracing::warn!("Game API: {}", error.message());
        std::io::Error::other("The game server is unavailable. Please try again later.")
    })?;
    let now = statistics.now.map(|now| Now {
        players: now.players,
        lobbies: now.lobbies,
        lobby_players: now.lobby_players,
    });
    let days: Vec<Day> = statistics
        .days
        .into_iter()
        .map(|day| Day {
            day: day.day,
            players: day.players,
            peak_players: day.peak_players,
            sign_ins: day.sign_ins,
            lobbies: day.lobbies,
            new_accounts: day.new_accounts,
        })
        .collect();

    Ok(inertia::render("Statistics", props! { now, days }))
}
