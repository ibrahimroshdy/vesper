//! The licence and the notices every copy of Vesper carries, built into the binary: `LICENSE`
//! (the GNU AGPL v3, Vesper is AGPL-3.0-only), `NOTICE`, and `THIRD-PARTY-NOTICES.txt` (every
//! third-party component with its licence, written by `tools/make_notices.py`).
//!
//! The server answers `/licence.txt` (the licence) and `/notices.txt` (the NOTICE, then the
//! third-party notices) with or without `DATA_DIR`; `vesper notices` prints all three, so the screen
//! program carries them too.

use std::io::Write;

pub const LICENCE: &str = include_str!("../../../LICENSE");
pub const NOTICE: &str = include_str!("../../../NOTICE");
pub const THIRD_PARTY: &str = include_str!("../../../THIRD-PARTY-NOTICES.txt");

/// `vesper notices`: the NOTICE, the licence and the third-party notices, each under a heading.
pub fn print(out: &mut impl Write) -> std::io::Result<()> {
    let rule = "=".repeat(100);
    out.write_all(NOTICE.as_bytes())?;
    for (title, text) in [
        (
            "LICENSE: the GNU Affero General Public License, version 3",
            LICENCE,
        ),
        ("THIRD-PARTY-NOTICES.txt", THIRD_PARTY),
    ] {
        write!(out, "\n{rule}\n{title}\n{rule}\n\n")?;
        out.write_all(text.as_bytes())?;
    }
    out.flush()
}

/// The hub's `/licence.txt` and `/notices.txt`.
#[cfg(feature = "hub")]
pub mod served {
    use super::{LICENCE, NOTICE, THIRD_PARTY};
    use axum::http::header;
    use axum::response::{IntoResponse, Response};

    fn text(body: String) -> Response {
        (
            [
                (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=3600"),
            ],
            body,
        )
            .into_response()
    }

    pub async fn licence_txt() -> Response {
        text(LICENCE.to_owned())
    }

    /// The NOTICE, then the third-party notices.
    pub async fn notices_txt() -> Response {
        text(format!("{NOTICE}\n{THIRD_PARTY}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_licence_is_the_agpl_and_every_manifest_says_so() {
        assert!(LICENCE.starts_with("                    GNU AFFERO GENERAL PUBLIC LICENSE\n"));
        assert!(LICENCE.contains("Version 3, 19 November 2007"));
        assert_eq!(env!("CARGO_PKG_LICENSE"), "AGPL-3.0-only");
        assert!(NOTICE.contains("Copyright (C) 2026 Ibrahim Roshdy"));
        assert!(NOTICE.contains("AGPL-3.0-only"));
    }

    #[test]
    fn the_third_party_notices_are_the_generated_file() {
        assert!(THIRD_PARTY.starts_with("Vesper: third-party notices\n"));
        // A few that must never fall off: the font, the TLS roots' agreement, the database.
        for name in ["Inter ", "webpki-roots ", "SQLite ", "ring "] {
            assert!(
                THIRD_PARTY.contains(&format!("\n{name}")),
                "{name} missing from THIRD-PARTY-NOTICES.txt"
            );
        }
    }

    #[test]
    fn vesper_notices_prints_the_notice_the_licence_and_the_third_party_notices() {
        let mut out = Vec::new();
        print(&mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with(NOTICE));
        let licence = out.find(LICENCE).expect("the licence");
        let third = out.find(THIRD_PARTY).expect("the third-party notices");
        assert!(licence < third);
        assert_eq!(
            out.len(),
            NOTICE.len()
                + LICENCE.len()
                + THIRD_PARTY.len()
                + 2 * (2 + 100 + 1 + 100 + 2)
                + "LICENSE: the GNU Affero General Public License, version 3".len()
                + "THIRD-PARTY-NOTICES.txt".len()
        );
    }
}
