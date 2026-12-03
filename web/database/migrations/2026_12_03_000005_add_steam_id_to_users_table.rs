//! The SteamID64 a user has proven, by signing in with Steam.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!("ALTER TABLE users ADD COLUMN steam_id text UNIQUE")
        .statement()
        .await?;

    Ok(())
}
