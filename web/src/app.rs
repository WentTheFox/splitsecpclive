use std::sync::{Arc, OnceLock};

use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;
use crate::smtp::{SmtpConfig, SmtpTransport};

pub fn configure() -> ApplicationBuilder {
    // Read with the rest of the configuration, which sees `.env` too, and used
    // when the middleware is set up.
    let proxies = Arc::new(OnceLock::<String>::new());
    let configured = Arc::clone(&proxies);

    Application::configure()
        .with_config(move |config, env| {
            let _ = configured.set(env.get("TRUSTED_PROXIES").unwrap_or_default());
            config.set(SmtpConfig {
                host: env.get("MAIL_HOST").unwrap_or_else(|| "localhost".into()),
                port: env.get("MAIL_PORT").unwrap_or(587),
                encryption: env.get("MAIL_ENCRYPTION").unwrap_or_else(|| "starttls".into()),
            });
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _mailer| {
                SmtpTransport::new(app.config().section::<SmtpConfig>())
            });
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(move |middleware, _| {
            // Behind a proxy that ends TLS: without trusting it, redirects and links
            // are http:// and every visitor has the proxy's address.
            let proxies: Vec<String> = proxies
                .get()
                .map(String::as_str)
                .unwrap_or_default()
                .split(',')
                .map(|proxy| proxy.trim().to_string())
                .filter(|proxy| !proxy.is_empty())
                .collect();
            if !proxies.is_empty() {
                middleware.trust_proxies(proxies);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
