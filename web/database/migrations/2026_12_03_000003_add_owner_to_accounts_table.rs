//! Which website user a game account belongs to, if any. The game server does
//! not read it.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!(
        "ALTER TABLE accounts ADD COLUMN user_id bigint REFERENCES users (id) ON DELETE SET NULL"
    )
    .statement()
    .await?;
    db::query!("CREATE INDEX accounts_user_id ON accounts (user_id)")
        .statement()
        .await?;

    Ok(())
}
