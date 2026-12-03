//! What the website needs to know about game accounts. The rules are the game
//! server's (`src/accounts.rs` and `src/crypto.rs` at the repository root),
//! copied because this crate is built on its own.

use md5::{Digest, Md5};

/// The game's password field takes at most 16 characters.
pub const MAX_PASSWORD: usize = 16;

/// Nothing easy to confuse, as it is typed by hand into the game.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789!#$%&+=?@*.";

/// The key the server stores for a game password. Slow on purpose.
pub fn derive_key(password: &str, pid: u32) -> [u8; 16] {
    let mut hash: [u8; 16] = Md5::digest(password.as_bytes()).into();
    for _ in 1..65000 + pid % 1024 {
        hash = Md5::digest(hash).into();
    }
    hash
}

/// A new 12 character game password.
pub fn generate_password() -> String {
    // Bytes past the last whole multiple would make some characters likelier.
    let limit = 256 - 256 % ALPHABET.len();
    let mut password = String::new();
    while password.len() < 12 {
        let mut byte = [0];
        getrandom::fill(&mut byte).expect("the OS random generator failed");
        if usize::from(byte[0]) < limit {
            password.push(char::from(ALPHABET[usize::from(byte[0]) % ALPHABET.len()]));
        }
    }
    password
}

/// 1 to 16 of a safe subset, and not a name that looks official.
pub fn valid_name(name: &str) -> bool {
    const RESERVED: [&str; 8] = [
        "guest",
        "admin",
        "administrator",
        "root",
        "system",
        "server",
        "quazal",
        "moderator",
    ];
    (1..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.ends_with(' ')
        && !name.contains("  ")
        && !RESERVED.contains(&name.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The expected key was computed independently, with Python's hashlib.
    #[test]
    fn keys_match_the_game_servers() {
        assert_eq!(
            derive_key("abc", 1000),
            [
                0xcf, 0x81, 0x89, 0xb1, 0x8d, 0x8e, 0xf1, 0xeb, 0xb6, 0x9b, 0xaf, 0xe9, 0xd1, 0x74, 0xf5, 0xd7
            ]
        );
    }

    #[test]
    fn passwords_fit_the_game() {
        let password = generate_password();
        assert!(password.len() == 12 && password.len() <= MAX_PASSWORD);
        assert_ne!(password, generate_password());
    }
}
