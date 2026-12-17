//! Which graphics card to draw on: a device can have several, and the first may have no screen
//! (a Pi's 3D unit, the graphics built into a PC that has a card of its own).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// The cards in `dir` (`/dev/dri`) in number order: card2 before card10.
pub fn cards(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(u32, PathBuf)> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_else(|_| Vec::new())
        .into_iter()
        .filter_map(|p| {
            let n = p.file_name()?.to_str()?.strip_prefix("card")?.parse();
            Some((n.ok()?, p))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, p)| p).collect()
}

/// No card could be drawn on.
#[derive(Debug)]
pub struct NoCard {
    /// A card has a screen, and another program (a desktop) holds it.
    pub held: bool,
    /// What each card said.
    pub why: Vec<String>,
}

impl fmt::Display for NoCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.why.is_empty() {
            f.write_str("no graphics card in /dev/dri")
        } else {
            f.write_str(&self.why.join("; "))
        }
    }
}

/// The first card `open` takes. `open` fails with `ResourceBusy` when another program holds the
/// card's screen.
pub fn first_open<D>(
    cards: &[PathBuf],
    mut open: impl FnMut(&Path) -> io::Result<D>,
) -> Result<D, NoCard> {
    let mut no = NoCard {
        held: false,
        why: Vec::new(),
    };
    for p in cards {
        match open(p) {
            Ok(d) => return Ok(d),
            Err(e) => {
                no.held |= e.kind() == io::ErrorKind::ResourceBusy;
                no.why.push(format!("{}: {e}", p.display()));
            }
        }
    }
    Err(no)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_come_in_number_order_and_nothing_else_does() {
        let dir = std::env::temp_dir().join(format!("vesper-cards-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["card10", "card2", "card0", "renderD128", "card1-old"] {
            std::fs::write(dir.join(n), "").unwrap();
        }
        let names: Vec<_> = cards(&dir)
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["card0", "card2", "card10"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(cards(&dir).is_empty(), "no /dev/dri is no cards");
    }

    fn paths() -> Vec<PathBuf> {
        vec!["/dev/dri/card0".into(), "/dev/dri/card1".into()]
    }

    #[test]
    fn a_first_card_with_no_screen_gives_way_to_one_that_has_it() {
        let got = first_open(&paths(), |p| {
            if p.ends_with("card1") {
                Ok("the screen")
            } else {
                Err(io::Error::other("no connected connector with modes"))
            }
        });
        assert_eq!(got.unwrap(), "the screen");
    }

    #[test]
    fn a_screen_another_program_holds_is_said_so() {
        let no = first_open::<()>(&paths(), |p| {
            Err(if p.ends_with("card1") {
                io::Error::new(io::ErrorKind::ResourceBusy, "another program holds it")
            } else {
                io::Error::other("no connected connector with modes")
            })
        })
        .unwrap_err();
        assert!(no.held);
        let said = no.to_string();
        assert!(said.contains("card0: no connected") && said.contains("card1: another program"));
        let none = first_open::<()>(&paths(), |_| Err(io::Error::other("nothing"))).unwrap_err();
        assert!(!none.held);
    }
}
