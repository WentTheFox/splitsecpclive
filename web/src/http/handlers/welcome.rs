use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::models::User;

pub async fn show(auth: Auth<User>) -> laravel::Result<Page> {
    let signed_in = auth.check().await?;
    Ok(inertia::render("Welcome", props! { signedIn => signed_in }))
}
