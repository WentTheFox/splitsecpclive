//! A reset email reaching a stand-in SMTP server through the `smtp` mailer.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, OnceLock};

use app::models::User;
use laravel::testing::prelude::*;

static RECEIVED: OnceLock<Mutex<Receiver<String>>> = OnceLock::new();

/// Accepts one message and sends back everything that was said to it.
fn stand_in() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sender, receiver) = channel();
    RECEIVED.set(Mutex::new(receiver)).unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(stream.try_clone().unwrap()).lines();
        let (mut received, mut in_data) = (String::new(), false);
        stream.write_all(b"220 test\r\n").unwrap();
        for line in lines.map_while(Result::ok) {
            received.push_str(&line);
            received.push('\n');
            if in_data && line != "." {
                continue;
            }
            if in_data {
                stream.write_all(b"250 queued\r\n").unwrap();
                break;
            }
            in_data = line == "DATA";
            let reply: &[u8] = if in_data { b"354 go on\r\n" } else { b"250 ok\r\n" };
            stream.write_all(reply).unwrap();
        }
        sender.send(received).unwrap();
    });
    port
}

fn app_with_smtp() -> Application {
    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp".to_string()),
            ("MAIL_HOST", "127.0.0.1".to_string()),
            ("MAIL_PORT", stand_in().to_string()),
            ("MAIL_ENCRYPTION", "none".to_string()),
        ])
        .create()
}

#[laravel::test(app = app_with_smtp)]
async fn reset_mail_goes_out_over_smtp(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let received = RECEIVED.get().unwrap().lock().unwrap();
    let received = received.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    assert!(received.contains(&format!("RCPT TO:<{}>", user.email)), "{received}");
    assert!(received.contains("Subject: Reset your password"), "{received}");

    Ok(())
}

#[test]
fn a_misspelt_encryption_is_refused() {
    let config = app::smtp::SmtpConfig {
        host: "localhost".into(),
        port: 25,
        encryption: "off".into(),
    };
    assert!(app::smtp::SmtpTransport::new(&config).is_err());
}
