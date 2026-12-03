//! What the game server keeps across a restart: one row, written when it stops
//! and taken when it starts.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("server_state", |table| {
            table.integer("id").primary();
            table.binary("data");
            table.timestamp("saved_at").use_current();
        })
        .await
}
