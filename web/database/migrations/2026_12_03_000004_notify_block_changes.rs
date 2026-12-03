//! Tells the game server, which listens on `blocks`, that blocks changed, so
//! that one lifted on the website takes effect without a restart.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!(
        "CREATE FUNCTION notify_blocks() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN PERFORM pg_notify('blocks', ''); RETURN NULL; END $$"
    )
    .statement()
    .await?;
    db::query!(
        "CREATE TRIGGER blocks_changed AFTER INSERT OR UPDATE OR DELETE ON blocks
         FOR EACH STATEMENT EXECUTE FUNCTION notify_blocks()"
    )
    .statement()
    .await?;

    Ok(())
}
