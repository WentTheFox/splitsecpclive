use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{auth, dashboard, passkeys, statistics, steam, two_factor, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/statistics", statistics::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/two-factor", two_factor::show_challenge);
        route.post("/two-factor", two_factor::challenge);
        route.post("/login/passkey/options", passkeys::sign_in_options);
        route.post("/login/passkey", passkeys::sign_in);
        route.get("/forgot-password", auth::show_forgot_password);
        route.post("/forgot-password", auth::send_reset_link);
        route.get("/reset-password/{token}", auth::show_reset_password);
        route.post("/reset-password", auth::reset_password);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
        route.get("/dashboard", dashboard::show);
        route.post("/game-accounts", dashboard::create);
        route.post("/game-accounts/claim", dashboard::claim);
        route.post("/game-accounts/claim-key", dashboard::claim_by_key);
        route.post("/game-accounts/password", dashboard::reset_password);
        route.post("/blocks/lift", dashboard::unblock);
        route.get("/steam/redirect", steam::redirect);
        route.get("/steam/callback", steam::callback);
        route.post("/steam/unlink", steam::unlink);
        route.get("/security", two_factor::show);
        route.post("/passkeys/options", passkeys::registration_options);
        route.post("/passkeys", passkeys::register);
        route.post("/passkeys/remove", passkeys::remove);
        route.post("/security/two-factor", two_factor::start);
        route.post("/security/two-factor/confirm", two_factor::confirm);
        route.post("/security/two-factor/disable", two_factor::disable);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
