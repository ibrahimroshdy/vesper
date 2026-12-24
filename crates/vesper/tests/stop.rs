//! The hub stops when it is told to: `docker stop` and every rollout send SIGTERM, and in a
//! container, where `vesper` is process 1, a signal nobody handles is ignored.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn the_hub_stops_at_once_when_told_to() {
    let dir = std::env::temp_dir().join(format!("vesper-stop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("dashboard.yaml");
    std::fs::write(
        &config,
        "timezone: Europe/London\nzones: {home: Europe/London, strip: []}\nwidgets:\n  homelab: {show: []}\n",
    )
    .unwrap();
    for signal in ["-TERM", "-INT"] {
        let mut hub = Command::new(env!("CARGO_BIN_EXE_vesper"))
            .args(["serve", "--port", "0", "--config"])
            .arg(&config)
            .env("HOST", "127.0.0.1")
            .env_remove("DATA_DIR")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut said = BufReader::new(hub.stderr.take().unwrap()).lines();
        let line = said
            .by_ref()
            .map_while(Result::ok)
            .find(|l| l.contains("listening on"))
            .expect("the hub starts");
        let addr = line
            .split("listening on ")
            .nth(1)
            .and_then(|s| s.split(' ').next())
            .unwrap()
            .to_owned();
        // A screen's connection, kept open between its polls, must not hold the hub up.
        let mut screen = std::net::TcpStream::connect(&addr).unwrap();
        screen
            .write_all(b"GET /api/v1/health HTTP/1.1\r\nHost: hub\r\n\r\n")
            .unwrap();
        assert!(screen.read(&mut [0u8; 512]).unwrap() > 0);

        let told = Instant::now();
        assert!(Command::new("kill")
            .args([signal, &hub.id().to_string()])
            .status()
            .unwrap()
            .success());
        let status = loop {
            if let Some(s) = hub.try_wait().unwrap() {
                break s;
            }
            if told.elapsed() > Duration::from_secs(6) {
                hub.kill().unwrap();
                panic!("still running 6 s after {signal}");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(status.code(), Some(0), "{signal}: {status}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
