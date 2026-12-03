//! Passkeys: signing in to the website without a password.

use laravel::db::{self, AnyTransaction};

pub async fn migrate(_tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The random handle a passkey stores to say whose it is.
    db::query!("ALTER TABLE users ADD COLUMN webauthn_id text UNIQUE")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE passkeys (
            id bigserial PRIMARY KEY,
            user_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
            name text NOT NULL,
            -- Hex, so that none is registered twice.
            credential_id text NOT NULL UNIQUE,
            -- The public key and counter, as JSON.
            credential text NOT NULL,
            created_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"
    )
    .statement()
    .await?;

    Ok(())
}
