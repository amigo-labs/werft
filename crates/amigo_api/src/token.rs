//! The session token of the API server.
//!
//! The server listens on localhost, which every web page open in a browser can
//! reach as well. What a page cannot do is read a file of the user: the server
//! writes a random token to one when it starts, and clients send it back.
//!
//! `AMIGO_API_TOKEN` in the environment of both sides replaces the file.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Environment variable that gives server and clients a token of your own.
pub const TOKEN_ENV: &str = "AMIGO_API_TOKEN";

/// A new token that cannot be guessed: 128 bits from two hashers, which std
/// seeds from the operating system's randomness.
pub(crate) fn generate() -> String {
    let now = std::time::SystemTime::now();
    let half = || {
        let mut hasher = RandomState::new().build_hasher();
        (now, std::process::id()).hash(&mut hasher);
        std::hash::Hasher::finish(&hasher)
    };
    format!("{:016x}{:016x}", half(), half())
}

/// The token for the server on `port`, as a client needs it: from
/// [`TOKEN_ENV`], else from the file the server wrote. `None` when there is
/// neither, for example because no server runs.
pub fn find(port: u16) -> Option<String> {
    from_env().or_else(|| read(&path(port)?))
}

/// Where the server on `port` writes its token. `None` without a home folder.
pub fn path(port: u16) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?)
    } else {
        PathBuf::from(std::env::var_os("HOME").filter(|v| !v.is_empty())?).join(".cache")
    };
    Some(base.join("amigo").join(format!("api-{port}.token")))
}

pub(crate) fn from_env() -> Option<String> {
    std::env::var(TOKEN_ENV).ok().filter(|t| !t.is_empty())
}

fn read(path: &Path) -> Option<String> {
    let token = std::fs::read_to_string(path).ok()?;
    let token = token.trim();
    (!token.is_empty()).then(|| token.to_string())
}

/// Write `token` to `path`, readable by this user only. A file left behind by
/// a server that was killed is replaced, so its permissions don't matter.
pub(crate) fn write(path: &Path, token: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(token.as_bytes())
}

/// Delete the file at `path` unless another server has written its own since.
pub(crate) fn remove(path: &Path, token: &str) {
    if read(path).as_deref() == Some(token) {
        let _ = std::fs::remove_file(path);
    }
}

/// Compare without stopping at the first difference, so that the time taken
/// says nothing about how much of a guess was right.
pub(crate) fn matches(expected: &str, given: &str) -> bool {
    !expected.is_empty()
        && expected.len() == given.len()
        && expected
            .bytes()
            .zip(given.bytes())
            .fold(0, |diff, (a, b)| diff | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_and_never_repeat() {
        let tokens: std::collections::HashSet<_> = (0..100).map(|_| generate()).collect();
        assert_eq!(tokens.len(), 100);
        assert!(tokens.iter().all(|t| t.len() == 32));
    }

    #[test]
    fn only_the_exact_token_matches() {
        assert!(matches("abc", "abc"));
        for wrong in ["", "ab", "abd", "abcd", "ABC"] {
            assert!(!matches("abc", wrong), "{wrong:?}");
        }
        assert!(!matches("", ""), "an empty token protects nothing");
    }

    #[test]
    fn the_file_is_private_and_replaced() {
        let dir = std::env::temp_dir().join(format!("amigo-token-{}", generate()));
        let file = dir.join("sub").join("api-1.token");
        write(&file, "first").unwrap();
        write(&file, "second").unwrap();
        assert_eq!(read(&file).as_deref(), Some("second"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        remove(&file, "first");
        assert!(file.exists(), "another server's token must stay");
        remove(&file, "second");
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
