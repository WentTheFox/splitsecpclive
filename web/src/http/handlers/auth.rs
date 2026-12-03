//! Website sign-up, sign-in and password resets. These are separate from game
//! accounts and their passwords.

use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, two_factor};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

pub async fn show_register() -> Page {
    inertia::render("auth/Register", ())
}

pub async fn register(auth: Auth<User>, Valid(form): Valid<SignUp>) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show))
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("auth/Login", ())
}

pub async fn login(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    rate_limit::clear(&key).await?;

    if two_factor::challenge_needed(&session, &user, login.remember).await? {
        return Ok(redirect!(two_factor::show_challenge));
    }
    auth.login(&user).remember(login.remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}

pub async fn show_forgot_password() -> Page {
    inertia::render("auth/ForgotPassword", ())
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPassword>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    // The same answer either way, so it never tells whether an account exists.
    Ok(Redirect::back().with("status", "If that email has an account, we've sent it a reset link."))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("auth/ResetPassword", props! { "token" => token, "email" => email })
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPassword>,
) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(show_login).with("status", "Your password has been reset."))
}
