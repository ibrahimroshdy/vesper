//! Secrets at rest (decision D49): the links and passwords of calendars added from the panel are
//! kept in the hub's database sealed with XChaCha20-Poly1305, a random 24-byte nonce for each
//! value, and associated data naming the row and the field (`vesper:calendar_feeds:7:link`), so
//! a sealed value copied into another row, or into another field of its own row, does not open.
//!
//! The key is `VESPER_SECRET_KEY` (exactly 64 hex characters) when it is set; anything else there
//! stops the hub at start, naming the variable and never the value. Unset, the key is
//! `DATA_DIR/secret.key`: 64 hex characters, made from the OS's random source the first time a
//! value is sealed, mode 0600. A value that does not open (the key changed or was lost) is never
//! an error the hub stops for: the caller shows it as a plain status and skips that calendar.
//!
//! Neither the key nor a value it opens is ever written to a log, an error or a `Debug`.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The environment variable holding the key.
pub const ENV: &str = "VESPER_SECRET_KEY";
/// The key's file under `DATA_DIR` when the variable is not set.
pub const FILE: &str = "secret.key";
/// The first byte of every sealed value: how it was sealed.
const FORMAT: u8 = 1;
const NONCE_BYTES: usize = 24;
/// Poly1305's tag.
const TAG_BYTES: usize = 16;

/// A secret in memory: a link or a password. `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Hidden(String);

impl Hidden {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
    /// The secret itself, for the one place that sends it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Hidden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[hidden]")
    }
}

/// The associated data binding a sealed value to its row and field.
pub fn aad(table: &str, id: i64, field: &str) -> String {
    format!("vesper:{table}:{id}:{field}")
}

/// A key written as 64 hex characters (either case), surrounding white space ignored.
pub fn parse_hex_key(s: &str) -> Option<[u8; 32]> {
    let s = s.as_bytes();
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in s.chunks_exact(2).enumerate() {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        *out.get_mut(i)? = u8::try_from(hi * 16 + lo).ok()?;
    }
    Some(out)
}

enum KeyState {
    Ready(Box<[u8; 32]>),
    /// No key yet: the file is made the first time a value is sealed.
    NotYet,
    /// A key file there is but cannot be used (why, never its content).
    Unusable(String),
}

struct Inner {
    key: Mutex<KeyState>,
    /// Where a key made here is written; `None` for a key from the environment or a test.
    file: Option<PathBuf>,
}

/// The hub's sealing key, made or read once. Cheap to clone.
#[derive(Clone)]
pub struct Secrets(Arc<Inner>);

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secrets { .. }")
    }
}

/// A sealed value that does not open: the key changed, was lost, or the value was tampered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable;

impl Secrets {
    /// A fixed key (`VESPER_SECRET_KEY`, tests).
    pub fn with_key(key: [u8; 32]) -> Self {
        Self(Arc::new(Inner {
            key: Mutex::new(KeyState::Ready(Box::new(key))),
            file: None,
        }))
    }

    /// The key for a hub with its data in `dir`: `env` (the value of `VESPER_SECRET_KEY`) when it
    /// is set and not empty, which must be 64 hex characters; else `dir/secret.key` when it is
    /// there, else one made on first need. A key file that cannot be read or is not 64 hex
    /// characters does not stop the hub: values sealed with it read as [`Unreadable`], and sealing
    /// fails with a message naming the file until it is moved away.
    pub fn load(env: Option<&str>, dir: &Path) -> Result<Self, String> {
        if let Some(v) = env.filter(|v| !v.is_empty()) {
            return parse_hex_key(v).map(Self::with_key).ok_or_else(|| {
                format!("{ENV} must be exactly 64 hex characters (openssl rand -hex 32 makes one)")
            });
        }
        let path = dir.join(FILE);
        let state = match std::fs::read_to_string(&path) {
            // Empty: the hub stopped between making the file and writing it, so nothing was ever
            // sealed with it.
            Ok(text) if text.is_empty() => KeyState::NotYet,
            Ok(text) => match parse_hex_key(text.trim()) {
                Some(k) => KeyState::Ready(Box::new(k)),
                None => KeyState::Unusable(not_a_key(&path)),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => KeyState::NotYet,
            Err(e) => {
                KeyState::Unusable(format!("{} cannot be read: {}", path.display(), e.kind()))
            }
        };
        Ok(Self(Arc::new(Inner {
            key: Mutex::new(state),
            file: Some(path),
        })))
    }

    /// Where the key is, in words for the start-up log (never the key).
    pub fn describe(&self) -> String {
        let state = self.0.key.lock().unwrap_or_else(|e| e.into_inner());
        match (&*state, &self.0.file) {
            (KeyState::Ready(_), None) => format!("the key from {ENV}"),
            (KeyState::Ready(_), Some(p)) => format!("the key in {}", p.display()),
            (KeyState::NotYet, Some(p)) => {
                format!("a key made in {} when first needed", p.display())
            }
            (KeyState::NotYet, None) => "no key".into(),
            (KeyState::Unusable(why), _) => format!("no usable key: {why}"),
        }
    }

    /// The key, making and writing it first when there is none yet.
    fn key_for_sealing(&self) -> Result<[u8; 32], String> {
        let mut state = self.0.key.lock().unwrap_or_else(|e| e.into_inner());
        match &*state {
            KeyState::Ready(k) => return Ok(**k),
            KeyState::Unusable(why) => return Err(format!("the hub's secret key: {why}")),
            KeyState::NotYet => {}
        }
        let Some(path) = self.0.file.clone() else {
            return Err("the hub has no secret key".into());
        };
        let key = make_key_file(&path)?;
        *state = KeyState::Ready(Box::new(key));
        Ok(key)
    }

    fn key_for_opening(&self) -> Option<[u8; 32]> {
        match &*self.0.key.lock().unwrap_or_else(|e| e.into_inner()) {
            KeyState::Ready(k) => Some(**k),
            _ => None,
        }
    }

    /// Seal `plain` for the row and field `aad` names.
    pub fn seal(&self, aad: &str, plain: &str) -> Result<Vec<u8>, String> {
        let key = self.key_for_sealing()?;
        let cipher = XChaCha20Poly1305::new(Key::from_slice(&key));
        let mut nonce = [0u8; NONCE_BYTES];
        getrandom::fill(&mut nonce).map_err(|e| format!("the OS random source failed: {e}"))?;
        let sealed = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plain.as_bytes(),
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| "the value could not be sealed".to_owned())?;
        let mut out = Vec::with_capacity(1 + NONCE_BYTES + sealed.len());
        out.push(FORMAT);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    /// Open a value sealed for `aad`. Anything wrong (no key, another key, another row or field,
    /// a changed byte, a short value) is [`Unreadable`], never a panic.
    pub fn open(&self, aad: &str, sealed: &[u8]) -> Result<Hidden, Unreadable> {
        let key = self.key_for_opening().ok_or(Unreadable)?;
        let (format, rest) = sealed.split_first().ok_or(Unreadable)?;
        if *format != FORMAT || rest.len() < NONCE_BYTES + TAG_BYTES {
            return Err(Unreadable);
        }
        let (nonce, body) = rest.split_at(NONCE_BYTES);
        let plain = XChaCha20Poly1305::new(Key::from_slice(&key))
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: body,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| Unreadable)?;
        String::from_utf8(plain).map(Hidden).map_err(|_| Unreadable)
    }
}

fn not_a_key(path: &Path) -> String {
    format!(
        "{} is not 64 hex characters; move it away to make a new key (calendars saved with the old one must be added again)",
        path.display()
    )
}

/// Make a key from the OS's random source and write it to `path` as 64 hex characters, readable
/// by the hub's user only. The file is whole from the moment it is there: written and synced
/// under another name beside it, then renamed, so a stop at any point leaves no key or this one.
/// One at a time, the directory locked: a key made meanwhile by another start is read instead,
/// and a file with anything else in it is left alone (an empty one holds no key).
fn make_key_file(path: &Path) -> Result<[u8; 32], String> {
    use std::io::Write;
    let failed = |e: std::io::Error| format!("{} cannot be written: {}", path.display(), e.kind());
    let dir = std::fs::File::open(path.parent().unwrap_or(Path::new("."))).map_err(failed)?;
    lock(&dir).map_err(failed)?;
    match std::fs::read_to_string(path) {
        Ok(text) if text.is_empty() => {}
        Ok(text) => return parse_hex_key(text.trim()).ok_or_else(|| not_a_key(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{} cannot be read: {}", path.display(), e.kind())),
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| format!("the OS random source failed: {e}"))?;
    let tmp = path.with_extension("key.new");
    // Left by a stop before the rename.
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(&tmp)
        .and_then(|mut f| {
            f.write_all(format!("{}\n", crate::keys::hex(&key)).as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&tmp, path))
        .and_then(|()| dir.sync_all())
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            failed(e)
        })?;
    Ok(key)
}

/// Wait until no one else holds `dir`, then hold it until it is closed (or the process ends).
/// (`File::lock` needs Rust 1.89.)
#[cfg(unix)]
fn lock(dir: &std::fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    loop {
        // SAFETY: the descriptor is `dir`'s, open for the whole call.
        if unsafe { libc::flock(dir.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

#[cfg(not(unix))]
fn lock(_dir: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const KEY: [u8; 32] = [7u8; 32];

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vesper-secret-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_value_sealed_for_a_row_opens_for_that_row_only() {
        let s = Secrets::with_key(KEY);
        let a = aad("calendar_feeds", 7, "link");
        let link = "https://calendar.example.com/private/feed.ics?token=sekrit-token";
        let sealed = s.seal(&a, link).unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("sekrit"));
        assert_eq!(s.open(&a, &sealed).unwrap().expose(), link);
        // Each seal has its own nonce: the same value twice is two different blobs.
        assert_ne!(s.seal(&a, link).unwrap(), sealed);
        // Moved to another row, or another field of its row: it does not open.
        assert_eq!(
            s.open(&aad("calendar_feeds", 8, "link"), &sealed),
            Err(Unreadable)
        );
        assert_eq!(
            s.open(&aad("calendar_accounts", 7, "password"), &sealed),
            Err(Unreadable)
        );
    }

    #[test]
    fn a_wrong_key_or_a_changed_byte_is_unreadable_never_a_panic() {
        let a = aad("calendar_accounts", 1, "password");
        let sealed = Secrets::with_key(KEY).seal(&a, "app-specific").unwrap();
        assert_eq!(
            Secrets::with_key([8u8; 32]).open(&a, &sealed),
            Err(Unreadable)
        );
        let s = Secrets::with_key(KEY);
        for i in 0..sealed.len() {
            let mut bad = sealed.clone();
            bad[i] ^= 1;
            assert_eq!(s.open(&a, &bad), Err(Unreadable), "byte {i}");
        }
        for n in 0..sealed.len() {
            assert_eq!(s.open(&a, &sealed[..n]), Err(Unreadable), "{n} bytes");
        }
        assert_eq!(format!("{:?}", s.open(&a, &sealed).unwrap()), "[hidden]");
        assert_eq!(format!("{s:?}"), "Secrets { .. }");
    }

    #[test]
    fn the_variable_must_be_64_hex_characters_and_the_error_never_repeats_it() {
        let d = dir("env");
        let good = "0123456789abcdefABCDEF0123456789abcdef0123456789abcdef0123456789";
        let s = Secrets::load(Some(good), &d).unwrap();
        assert!(s.describe().contains(ENV));
        for bad in [
            "short",
            &good[..63],
            &format!("{good}0"),
            &good.replace('0', "g"),
            "zz-not-hex-but-sixty-four-characters-long-zz-not-hex-but-sixty-4",
            &format!("{good}\n"),
            "  ",
        ] {
            let e = Secrets::load(Some(bad), &d).unwrap_err();
            assert!(e.starts_with(ENV), "{e}");
            assert!(!e.contains(bad), "{e}");
        }
        // Empty is unset: the file is used.
        assert!(Secrets::load(Some(""), &d)
            .unwrap()
            .describe()
            .contains(FILE));
        assert!(!d.join(FILE).exists(), "nothing made before it is needed");
    }

    #[test]
    fn the_key_file_is_made_on_first_need_readable_by_its_owner_only() {
        let d = dir("file");
        let s = Secrets::load(None, &d).unwrap();
        let a = aad("calendar_feeds", 1, "link");
        // Nothing to open with before there is a key.
        assert_eq!(s.open(&a, &[1u8; 64]), Err(Unreadable));
        assert!(!d.join(FILE).exists());
        let sealed = s.seal(&a, "https://calendar.example.com/a.ics").unwrap();
        let text = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(text.trim().len(), 64);
        assert!(parse_hex_key(text.trim()).is_some());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(d.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // The next start reads the same key and opens what was sealed.
        let again = Secrets::load(None, &d).unwrap();
        assert_eq!(
            again.open(&a, &sealed).unwrap().expose(),
            "https://calendar.example.com/a.ics"
        );
        // The file gone (lost): nothing opens, and the next seal makes a new key.
        std::fs::remove_file(d.join(FILE)).unwrap();
        let lost = Secrets::load(None, &d).unwrap();
        assert_eq!(lost.open(&a, &sealed), Err(Unreadable));
        lost.seal(&a, "x").unwrap();
        assert_eq!(lost.open(&a, &sealed), Err(Unreadable));
        // A damaged file: nothing opens, sealing names the file, the hub still starts.
        std::fs::write(d.join(FILE), "not a key\n").unwrap();
        let damaged = Secrets::load(None, &d).unwrap();
        assert_eq!(damaged.open(&a, &sealed), Err(Unreadable));
        let e = damaged.seal(&a, "x").unwrap_err();
        assert!(e.contains(FILE) && !e.contains("not a key"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_key_file_holds_no_key_and_is_replaced() {
        // What a stop between making the file and writing it left behind.
        let d = dir("empty");
        std::fs::write(d.join(FILE), "").unwrap();
        let s = Secrets::load(None, &d).unwrap();
        assert!(s.describe().contains("when first needed"), "{s:?}");
        let a = aad("calendar_feeds", 1, "link");
        let sealed = s.seal(&a, "https://calendar.example.com/a.ics").unwrap();
        let again = Secrets::load(None, &d).unwrap();
        assert_eq!(
            again.open(&a, &sealed).unwrap().expose(),
            "https://calendar.example.com/a.ics"
        );
        // Emptied, or made empty by another start, after this one looked.
        std::fs::remove_file(d.join(FILE)).unwrap();
        let s = Secrets::load(None, &d).unwrap();
        std::fs::write(d.join(FILE), "").unwrap();
        let sealed = s.seal(&a, "x").unwrap();
        assert!(Secrets::load(None, &d).unwrap().open(&a, &sealed).is_ok());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(d.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // Nothing else is left beside it.
        let files: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        assert_eq!(files, [FILE]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_is_wrong_is_refused_and_never_written_over() {
        let d = dir("wrong");
        let short = "0123456789abcdef";
        for text in ["not a key\n", "\n", " ", short] {
            // There at the start, and put there after it.
            std::fs::write(d.join(FILE), text).unwrap();
            let there = Secrets::load(None, &d).unwrap();
            std::fs::remove_file(d.join(FILE)).unwrap();
            let after = Secrets::load(None, &d).unwrap();
            std::fs::write(d.join(FILE), text).unwrap();
            for s in [there, after] {
                let e = s.seal("a", "x").unwrap_err();
                assert!(e.contains("not 64 hex characters"), "{text:?}: {e}");
                assert!(!e.contains(short), "{e}");
                assert_eq!(std::fs::read_to_string(d.join(FILE)).unwrap(), text);
            }
        }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_first_uses_at_once_end_with_one_key_that_opens_both() {
        for round in 0..40 {
            let d = dir(&format!("twice-{round}"));
            // Half of them starting from an empty file.
            if round % 2 == 1 {
                std::fs::write(d.join(FILE), "").unwrap();
            }
            let ready = std::sync::Barrier::new(2);
            let sealed: Vec<Vec<u8>> = std::thread::scope(|t| {
                let one = || {
                    let s = Secrets::load(None, &d).unwrap();
                    ready.wait();
                    s.seal("a", "x").unwrap()
                };
                let (a, b) = (t.spawn(one), t.spawn(one));
                vec![a.join().unwrap(), b.join().unwrap()]
            });
            let s = Secrets::load(None, &d).unwrap();
            for v in sealed {
                assert_eq!(
                    s.open("a", &v).map(|h| h.expose().to_owned()),
                    Ok("x".into()),
                    "round {round}"
                );
            }
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
