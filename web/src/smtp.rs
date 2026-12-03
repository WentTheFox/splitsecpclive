//! An `smtp` mailer, which Laravel for Rust does not include. Set
//! `MAIL_MAILER=smtp`, `MAIL_HOST`, `MAIL_PORT` and `MAIL_ENCRYPTION`.
//! It does not authenticate, so it is for a relay that trusts this host.

use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, header::ContentType};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    /// `starttls` (the default), `tls`, or `none` for plain text.
    pub encryption: String,
}

pub struct SmtpTransport(AsyncSmtpTransport<Tokio1Executor>);

impl SmtpTransport {
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let host = config.host.as_str();
        let builder = match config.encryption.as_str() {
            "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)?,
            "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(host)?,
            // Never fall back to plain text because of a typo.
            other => return Err(std::io::Error::other(format!("unknown MAIL_ENCRYPTION {other:?}")).into()),
        };
        Ok(SmtpTransport(builder.port(config.port).build()))
    }
}

fn mailbox(address: &Address) -> laravel::Result<Mailbox> {
    Ok(Mailbox::new(
        address.name().map(str::to_string),
        address.email().parse()?,
    ))
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        if !email.attachments().is_empty() {
            return Err(std::io::Error::other("the smtp mailer does not send attachments").into());
        }
        let mut message = Message::builder().from(mailbox(email.from())?).subject(email.subject());
        for address in email.to() {
            message = message.to(mailbox(address)?);
        }
        for address in email.cc() {
            message = message.cc(mailbox(address)?);
        }
        for address in email.bcc() {
            message = message.bcc(mailbox(address)?);
        }
        for address in email.reply_to() {
            message = message.reply_to(mailbox(address)?);
        }
        let text = email.text().unwrap_or_default().to_string();
        let message = match email.html() {
            Some(html) => message.multipart(MultiPart::alternative_plain_html(text, html.to_string()))?,
            None => message.header(ContentType::TEXT_PLAIN).body(text)?,
        };
        self.0.send(message).await?;

        Ok(SentMessage::default())
    }
}
