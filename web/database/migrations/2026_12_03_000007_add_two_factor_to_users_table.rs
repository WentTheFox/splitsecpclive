//! Two-factor sign-in with an authenticator app (TOTP).

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    db::query!(
        "ALTER TABLE users
            -- Encrypted with APP_KEY. Not in use until confirmed.
            ADD COLUMN totp_secret text,
            ADD COLUMN totp_enabled boolean NOT NULL DEFAULT false,
            -- The last time step a code was accepted for, so that none works twice.
            ADD COLUMN totp_last_step bigint NOT NULL DEFAULT 0,
            -- SHA-256 of each unused recovery code, space separated.
            ADD COLUMN totp_recovery text NOT NULL DEFAULT ''"
    )
    .statement()
    .await?;

    Ok(())
}
