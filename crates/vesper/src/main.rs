//! One binary: the hub, the screen program, and the command that manages a hub.
//!
//!   vesper screens | see | message | pages | layout ...   a hub from the command line, and
//!   vesper mcp                                    the same for agents, over MCP (see [`cli`])
//!
//!   vesper serve   [--config PATH] [--port N]     the hub, or the plain widget API
//!   vesper kiosk   [--endpoint URL] [--display auto|drm[:PATH]|fb[:PATH]|png:DIR] [--size WxH] [--frames N] [--dwell SECS] [--page NAME] [--theme auto|day|night|deep]
//!                  [--hub URL] [--state DIR] [--suggest-name NAME]
//!       --hub (env VESPER_HUB) makes the screen belong to a hub: it enrols, shows a claim code and
//!       then draws the hub's layout; --state (env VESPER_STATE, default /var/lib/vesper) holds
//!       its key and its last layout and data; --suggest-name goes with the enrolment.
//!   vesper preview OUT.png [--at ISO] [--size WxH] [--endpoint URL]
//!   vesper probe                                  what the display stack looks like
//!   vesper hash-password                          reads a password twice, prints its argon2id hash
//!                                                 (for VESPER_PASSWORD_HASH)
//!   vesper notices                                prints the NOTICE, the licence (AGPL-3.0-only)
//!                                                 and the third-party notices built into it
//!
//! The server also serves `GET /frame.png` (the live screen, for previews), `GET /mirror` (that
//! screen in a browser; it is `/` too when the hub is off), the panel at `/` when the hub is on
//! (`DATA_DIR` set), the licence at `/licence.txt` and the notices at `/notices.txt` either way,
//! and `GET /kiosk/vesper` (the screen program for each architecture, so a screen runs the hub's
//! own version).
//!
//! That screen program is this binary without the `hub` feature: `kiosk`, `probe`, `preview`,
//! `notices` and `version`.

#[cfg(feature = "hub")]
mod cli;
#[cfg(feature = "hub")]
mod metrics;
mod notices;
#[cfg(feature = "hub")]
mod panel;
#[cfg(feature = "hub")]
mod password;
#[cfg(all(test, feature = "hub"))]
mod screen_tests;
#[cfg(feature = "hub")]
mod serve;

use anyhow::{anyhow, bail, Result};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use vesper_kiosk::{run, Options};

#[cfg(feature = "hub")]
use cli::HELP;
#[cfg(not(feature = "hub"))]
const HELP: &str = "\
Vesper's screen program, as a hub hands it to its screens.

  vesper kiosk --hub URL                  show a hub's pages on this machine's display
  vesper probe                            what the display is
  vesper preview OUT.png | notices | version

Docs: https://ibrahimroshdy.com/vesper/";

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn size(args: &[String], default: (u32, u32)) -> Result<(u32, u32)> {
    match flag(args, "--size") {
        None => Ok(default),
        Some(s) => {
            let (w, h) = s
                .split_once('x')
                .ok_or_else(|| anyhow!("--size wants WxH, got {s:?}"))?;
            Ok((w.parse()?, h.parse()?))
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        #[cfg(feature = "hub")]
        Some("serve") => {
            let config = flag(&args, "--config")
                .or_else(|| std::env::var("CONFIG_PATH").ok())
                .unwrap_or_else(|| "config/dashboard.example.yaml".into());
            let port: u16 = flag(&args, "--port")
                .or_else(|| std::env::var("PORT").ok())
                .map(|p| p.parse())
                .transpose()?
                .unwrap_or(8080);
            serve::run(PathBuf::from(config), port)
        }
        Some("kiosk") => {
            let o = kiosk_options(&args, |k| std::env::var(k).ok())?;
            let stop = Arc::new(AtomicBool::new(false));
            run(o, stop)
        }
        Some("preview") => preview(&args[1..]),
        Some("probe") => {
            print!("{}", vesper_kiosk::probe::report());
            Ok(())
        }
        #[cfg(feature = "hub")]
        Some("hash-password") => password::run(),
        Some("notices") => match notices::print(&mut std::io::stdout().lock()) {
            // `vesper notices | head` closes the pipe early: that is not an error.
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
            _ => Ok(()),
        },
        Some("version") | Some("--version") => {
            println!("vesper {}", build_version(|k| std::env::var(k).ok()));
            Ok(())
        }
        Some("help") | Some("--help") | Some("-h") => {
            println!("{HELP}");
            Ok(())
        }
        #[cfg(feature = "hub")]
        Some(c) if cli::takes(c) => match cli::run(&args) {
            Ok(()) => Ok(()),
            Err(e) => {
                eprintln!("vesper: {e}");
                std::process::exit(1)
            }
        },
        Some(c) => {
            eprintln!("vesper: there is no command {c:?}\n\n{HELP}");
            std::process::exit(2)
        }
        None => {
            eprintln!("{HELP}");
            std::process::exit(2)
        }
    }
}

/// This build's version: `APP_VERSION` when set (the release label, at run time or baked in
/// at build time), else `v<crate version>-dev`, so a build from source never passes for a
/// release. `vesper version` prints it and a screen draws it.
fn build_version(env: impl Fn(&str) -> Option<String>) -> String {
    let set = |v: Option<String>| v.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    set(env("APP_VERSION")).unwrap_or_else(|| vesper_types::release_label().into())
}

/// The kiosk's flags, falling back to `env` (the process environment) where a flag has one.
fn kiosk_options(args: &[String], env: impl Fn(&str) -> Option<String>) -> Result<Options> {
    let mut o = Options {
        version: build_version(&env),
        ..Options::default()
    };
    if let Some(e) = flag(args, "--endpoint").or_else(|| env("VESPER_ENDPOINT")) {
        o.endpoint = e;
    }
    o.size = size(args, o.size)?;
    o.max_frames = flag(args, "--frames").map(|n| n.parse()).transpose()?;
    if let Some(d) = flag(args, "--dwell") {
        o.dwell = parse_dwell(&d)?;
    }
    if let Some(t) = flag(args, "--theme").or_else(|| env("VESPER_THEME")) {
        o.theme = vesper_core::palette::Theme::parse(&t)
            .ok_or_else(|| anyhow!("--theme wants auto|day|night|deep, got {t:?}"))?;
    }
    // `--screen` is its name before 0.7; a unit written then still says so.
    if let Some(s) = flag(args, "--page").or_else(|| flag(args, "--screen")) {
        o.pin = Some(
            vesper_core::scene::Page::parse(&s).ok_or_else(|| anyhow!("unknown --page {s:?}"))?,
        );
    }
    if let Some(d) = flag(args, "--display") {
        o.display = parse_display(&d)?;
    }
    if let Some(h) = flag(args, "--hub").or_else(|| env("VESPER_HUB")) {
        vesper_kiosk::http::parse_url(&h).map_err(|e| anyhow!("--hub: {e}"))?;
        o.hub = Some(h);
    }
    if let Some(d) = flag(args, "--state").or_else(|| env("VESPER_STATE")) {
        o.state = PathBuf::from(d);
    }
    o.suggested_name = flag(args, "--suggest-name");
    Ok(o)
}

/// `--dwell`: whole seconds, at least one.
fn parse_dwell(s: &str) -> Result<u32> {
    match s.parse::<u32>() {
        Ok(d) if d >= 1 => Ok(d),
        _ => bail!("--dwell wants whole seconds, at least 1, got {s:?}"),
    }
}

fn parse_display(s: &str) -> Result<vesper_kiosk::run::DisplayChoice> {
    use vesper_kiosk::run::DisplayChoice as D;
    Ok(match s.split_once(':') {
        None if s == "auto" => D::Auto,
        None if s == "drm" => D::Drm("/dev/dri/card0".into()),
        None if s == "fb" => D::Fb("/dev/fb0".into()),
        Some(("drm", p)) => D::Drm(p.into()),
        Some(("fb", p)) => D::Fb(p.into()),
        Some(("png", p)) => D::Png(p.into()),
        _ => bail!("--display wants auto | drm[:PATH] | fb[:PATH] | png:DIR, got {s:?}"),
    })
}

/// Fetch the live widgets once and write one frame to a PNG.
fn preview(args: &[String]) -> Result<()> {
    use vesper_core::scene::{Link, Model, Renderer};
    let out = args
        .first()
        .ok_or_else(|| anyhow!("preview wants an output path"))?;
    let endpoint = flag(args, "--endpoint").unwrap_or_else(|| "http://localhost:7900".into());
    let (w, h) = size(args, (1680, 1050))?;
    let base = vesper_kiosk::http::parse_url(&endpoint).map_err(|e| anyhow!(e))?;
    let get = |p: &str| {
        vesper_kiosk::http::get(&base, p, std::time::Duration::from_secs(5)).map_err(|e| anyhow!(e))
    };
    let mut shared = vesper_kiosk::poll::Shared::default();
    vesper_kiosk::poll::apply_widgets(&mut shared, &get("/api/v1/widgets")?)
        .map_err(|e| anyhow!(e))?;
    if let Ok(c) = get("/api/v1/config") {
        let _ = vesper_kiosk::poll::apply_config(&mut shared, &c);
    }
    let now = match flag(args, "--at") {
        Some(a) => {
            vesper_core::timez::parse_iso(&a).ok_or_else(|| anyhow!("--at wants RFC 3339"))?
        }
        None => vesper_kiosk::poll::unix_now(),
    };
    let mut layout = shared.layout.clone();
    if let Some(t) = flag(args, "--theme") {
        layout.theme = vesper_core::palette::Theme::parse(&t)
            .ok_or_else(|| anyhow!("--theme wants auto|day|night|deep"))?
            .into();
    }
    let mut r = Renderer::new(w, h);
    let mut m = Model::new(now, &layout, &shared.widgets);
    m.rev = shared.rev;
    m.link = Link::Live;
    let version = build_version(|k| std::env::var(k).ok());
    m.version = Some(&version);
    m.endpoint = &endpoint;
    m.pin = flag(args, "--page")
        .or_else(|| flag(args, "--screen"))
        .and_then(|s| vesper_core::scene::Page::parse(&s));
    r.render(&m);
    std::fs::write(out, r.png().map_err(|e| anyhow!(e))?)?;
    eprintln!("wrote {out} ({w}x{h})");
    Ok(())
}

#[cfg(test)]
mod version_tests {
    use super::build_version;

    #[test]
    fn the_build_version_is_the_release_label_when_set() {
        assert_eq!(
            build_version(|k| (k == "APP_VERSION").then(|| "v0.1.26".to_string())),
            "v0.1.26"
        );
        // Unset or empty: what was baked in at build time, else a dev label that can never
        // pass for a release tag.
        let fallback = vesper_types::release_label();
        assert_eq!(build_version(|_| None), fallback);
        assert_eq!(build_version(|_| Some("  ".into())), fallback);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn kiosk_flags_without_a_hub_are_as_before() {
        let o = kiosk_options(
            &args("kiosk --endpoint http://10.0.0.5:7900 --dwell 5"),
            |_| None,
        )
        .unwrap();
        assert_eq!(o.endpoint, "http://10.0.0.5:7900");
        assert_eq!(o.dwell, 5);
        assert_eq!(o.hub, None);
        assert_eq!(o.suggested_name, None);
        assert_eq!(o.state, PathBuf::from("/var/lib/vesper"));
    }

    #[test]
    fn kiosk_takes_a_hub_a_state_dir_and_a_suggested_name() {
        let o = kiosk_options(
            &args("kiosk --hub http://192.168.1.21:30790 --state /tmp/w --suggest-name Kitchen"),
            |_| None,
        )
        .unwrap();
        assert_eq!(o.hub.as_deref(), Some("http://192.168.1.21:30790"));
        assert_eq!(o.state, PathBuf::from("/tmp/w"));
        assert_eq!(o.suggested_name.as_deref(), Some("Kitchen"));
        // From the environment too; a flag wins over it.
        let env = |k: &str| match k {
            "VESPER_HUB" => Some("http://hub:1".to_string()),
            "VESPER_STATE" => Some("/srv/vesper".to_string()),
            _ => None,
        };
        let o = kiosk_options(&args("kiosk"), env).unwrap();
        assert_eq!(o.hub.as_deref(), Some("http://hub:1"));
        assert_eq!(o.state, PathBuf::from("/srv/vesper"));
        let o = kiosk_options(&args("kiosk --hub http://other:2"), env).unwrap();
        assert_eq!(o.hub.as_deref(), Some("http://other:2"));
        assert!(kiosk_options(&args("kiosk --hub https://hub:1"), |_| None).is_err());
    }

    #[test]
    fn dwell_takes_whole_seconds() {
        assert_eq!(parse_dwell("14").unwrap(), 14);
        assert_eq!(parse_dwell("3").unwrap(), 3);
        for bad in ["0", "2.5", "-1", "soon"] {
            assert!(parse_dwell(bad).is_err(), "{bad}");
        }
    }
}
