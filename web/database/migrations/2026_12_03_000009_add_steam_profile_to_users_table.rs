//! The Steam name and picture shown for a linked account, as they were when linked.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!("ALTER TABLE users ADD COLUMN steam_name text, ADD COLUMN steam_avatar text")
        .statement()
        .await?;

    Ok(())
}
