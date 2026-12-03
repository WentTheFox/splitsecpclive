use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            // A game password to show once, right after it was made.
            gamePassword => request.session().ok().and_then(|session| {
                Some(serde_json::json!({
                    "account": session.get::<String>("game_account")?,
                    "password": session.get::<String>("game_password")?,
                }))
            }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
