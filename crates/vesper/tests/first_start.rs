//! The hub's first start and its last moment, as its container sees them: a mistake in the
//! environment stops it before it writes anything, and a clean stop leaves the whole database in
//! `vesper.db`.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use vesper_server::store::Store;

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vesper-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("dashboard.yaml"),
        "timezone: Europe/London\nzones: {home: Europe/London}\nsources: {weather: false, prayer: false}\n",
    )
    .unwrap();
    dir
}

/// The hub with its data in `dir/data` and nothing of this machine's own environment.
fn hub(dir: &Path, env: &[(&str, &str)]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_vesper"));
    c.args(["serve", "--port", "0", "--config"])
        .arg(dir.join("dashboard.yaml"))
        .env_clear()
        .env("HOST", "127.0.0.1")
        .env("DATA_DIR", dir.join("data"))
        .envs(env.iter().copied())
        .stderr(Stdio::piped());
    c
}

/// What the hub says until it listens, and its address; `None` when it stopped instead.
fn start(hub: &mut Child) -> (String, Option<String>) {
    let mut said = String::new();
    let addr = BufReader::new(hub.stderr.take().unwrap())
        .lines()
        .map_while(Result::ok)
        .find_map(|l| {
            said += &format!("{l}\n");
            let at = l.split("listening on ").nth(1)?;
            Some(at.split(' ').next()?.to_owned())
        });
    (said, addr)
}

fn request(addr: &str, what: &str, body: &str) -> String {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(
        s,
        "{what} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).unwrap();
    r
}

#[test]
fn a_mistake_in_the_environment_stops_the_hub_before_it_makes_a_database() {
    // What a shell makes of a hash in double quotes: its $argon2id and the rest are gone.
    let mangled = "=19=19456,t=2,p=1";
    for (var, value, says) in [
        (
            "VESPER_PASSWORD_HASH",
            mangled,
            "Put the hash in single quotes, so its $ signs are kept",
        ),
        (
            "VESPER_PASSWORD_HASH",
            "$argon2id$v=19",
            "Put the hash in single quotes, so its $ signs are kept",
        ),
        ("VESPER_PANEL_URL", "vesper", "starts with https://"),
        ("VESPER_TRUSTED_PROXIES", "traefik", "not an address"),
        ("VESPER_MESSAGE_TOKEN", "short", "32"),
        ("VESPER_SECRET_KEY", "short", "64"),
    ] {
        let dir = fresh("bad-env");
        let out = hub(&dir, &[(var, value)]).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{var}={value} started: {said}");
        assert!(said.contains(var) && said.contains(says), "{said}");
        assert!(
            !dir.join("data/vesper.db").exists(),
            "{var}: a failed first start left a database"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A hub whose screens are all browsers works with any address there, so an update must not stop it.
#[test]
fn a_screen_address_no_screen_can_use_is_a_warning_and_the_hub_starts() {
    for (value, says) in [
        ("https://vesper.example.com", "screens speak plain http"),
        ("192.168.1.10:7900", "starts with http://"),
    ] {
        let dir = fresh("screen-url");
        let mut h = hub(&dir, &[("VESPER_HUB_URL", value)]).spawn().unwrap();
        let (said, addr) = start(&mut h);
        // Asked on this machine, the installer has no address a screen can use and asks for one,
        // rather than set a screen up that reaches nobody.
        let script = addr.map(|a| request(&a, "GET /install", ""));
        let _ = h.kill();
        let _ = h.wait();
        let script = script.unwrap_or_else(|| panic!("{value} stopped the hub: {said}"));
        assert!(script.contains("Set VESPER_HUB_URL on the hub"), "{script}");
        assert!(
            said.contains("VESPER_HUB_URL") && said.contains(says),
            "{said}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_clean_stop_leaves_everything_in_the_one_database_file() {
    let dir = fresh("clean-stop");
    let backups = dir.join("backups");
    let mut h = hub(&dir, &[("BACKUP_DIR", backups.to_str().unwrap())])
        .spawn()
        .unwrap();
    let addr = start(&mut h).1.expect("the hub starts");
    // A screen's connection, open between its polls.
    let mut screen = std::net::TcpStream::connect(&addr).unwrap();
    screen
        .write_all(b"GET /api/v1/health HTTP/1.1\r\nHost: hub\r\n\r\n")
        .unwrap();
    assert!(screen.read(&mut [0u8; 512]).unwrap() > 0);
    let r = request(
        &addr,
        "POST /api/v1/enrol",
        r#"{"key":"screen-key-aaaaaaaaaaaaaaaaaaaa","version":"0.4.0","profile":{"width":1280,"height":800,"depth":"rgb","refreshSecs":1,"animated":true}}"#,
    );
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    let code = r.split("\"code\":\"").nth(1).unwrap();
    let code = code.split('"').next().unwrap().to_owned();
    assert!(Command::new("kill")
        .args(["-TERM", &h.id().to_string()])
        .status()
        .unwrap()
        .success());
    assert!(h.wait().unwrap().success());
    let wal = std::fs::metadata(dir.join("data/vesper.db-wal")).map_or(0, |m| m.len());
    assert_eq!(wal, 0, "changes left beside the database");
    // The one file alone, as a copy of it would be opened.
    let copy = dir.join("copy.db");
    std::fs::copy(dir.join("data/vesper.db"), &copy).unwrap();
    let store = Store::open(&copy).unwrap();
    assert!(store.layout("living-room").is_ok());
    let waiting = store.pending().unwrap();
    assert!(waiting.iter().any(|w| w.code == code), "{waiting:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn help_points_to_the_docs_not_to_a_source_file() {
    let out = Command::new(env!("CARGO_BIN_EXE_vesper"))
        .arg("--help")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("https://ibrahimroshdy.com/vesper/"), "{said}");
    assert!(!said.contains("crates/"), "{said}");
}
