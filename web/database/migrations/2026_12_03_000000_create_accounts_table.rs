//! Game accounts, read by the game server. Databases from before the web app
//! already have this table, which is then left as it is.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("accounts").await? {
        return Ok(());
    }

    tx.schema()
        .create("accounts", |table| {
            table.integer("pid").primary();
            table.text("username").unique();
            // The key derived from the game password, 16 bytes.
            table.binary("kerberos_key");
            table.timestamp("created_at").use_current();
        })
        .await?;

    // Player IDs, handed out by the game server.
    db::query!("CREATE SEQUENCE account_pid AS integer START 1000")
        .statement()
        .await?;

    Ok(())
}
