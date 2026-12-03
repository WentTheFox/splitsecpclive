//! Who has removed whom from their friends in the game. Everybody is otherwise
//! a friend, so only these exceptions are stored.

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("blocks", |table| {
            table.integer("pid");
            table.integer("blocked_pid");
            table.timestamp("created_at").use_current();
            table.primary(["pid", "blocked_pid"]);
        })
        .await
}
