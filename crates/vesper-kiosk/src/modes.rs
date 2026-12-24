//! Which of a connector's modes to offer and which to set: the part of DRM output that is worth
//! testing without a screen (the ioctls live in `drm_out`, Linux only).
//!
//! The kernel lists a connector's modes best first with one flagged preferred (usually the
//! panel's native size). Interlaced and double-scan modes are left out: the screen draws whole
//! frames into a dumb buffer and a TV's 1080i is no sharper than its 1080p. The same size and
//! refresh listed twice (59.94 and 60 Hz both report 60) is one mode.

use vesper_types::{sort_modes, DisplayMode};

/// One mode as the connector lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub mode: DisplayMode,
    pub preferred: bool,
    /// Interlaced or double-scan.
    pub odd: bool,
}

/// The modes to offer the panel: progressive ones, each once, most pixels first.
pub fn offered(list: &[Listed]) -> Vec<DisplayMode> {
    let mut out: Vec<DisplayMode> = list.iter().filter(|l| !l.odd).map(|l| l.mode).collect();
    sort_modes(&mut out);
    out
}

/// The connector's best mode: the one flagged preferred (progressive first), else the first
/// progressive one, else the first of all.
pub fn preferred(list: &[Listed]) -> Option<usize> {
    list.iter()
        .position(|l| l.preferred && !l.odd)
        .or_else(|| list.iter().position(|l| l.preferred))
        .or_else(|| list.iter().position(|l| !l.odd))
        .or(if list.is_empty() { None } else { Some(0) })
}

/// The mode to set: the one asked for when the connector lists it (progressive, the preferred
/// entry of equals first), else the preferred one. `None` asks for the preferred one.
pub fn pick(list: &[Listed], want: Option<DisplayMode>) -> Option<usize> {
    let Some(w) = want else {
        return preferred(list);
    };
    let same = |l: &Listed| l.mode == w && !l.odd;
    list.iter()
        .position(|l| same(l) && l.preferred)
        .or_else(|| list.iter().position(same))
        .or_else(|| preferred(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(w: u32, h: u32, hz: u32, preferred: bool, odd: bool) -> Listed {
        Listed {
            mode: DisplayMode::new(w, h, hz),
            preferred,
            odd,
        }
    }

    /// A TV's list as a Pi's kernel reports it: 4K at 30 preferred, 1080p twice (60 and
    /// 59.94), 1080i, and the small modes.
    fn tv() -> Vec<Listed> {
        vec![
            l(3840, 2160, 30, true, false),
            l(1920, 1080, 60, false, false),
            l(1920, 1080, 60, false, false),
            l(1920, 1080, 60, false, true),
            l(1920, 1080, 50, false, false),
            l(1280, 720, 60, false, false),
            l(720, 576, 50, false, false),
        ]
    }

    #[test]
    fn the_panel_is_offered_each_progressive_mode_once() {
        assert_eq!(
            offered(&tv()),
            vec![
                DisplayMode::new(3840, 2160, 30),
                DisplayMode::new(1920, 1080, 60),
                DisplayMode::new(1920, 1080, 50),
                DisplayMode::new(1280, 720, 60),
                DisplayMode::new(720, 576, 50),
            ]
        );
    }

    #[test]
    fn auto_is_the_preferred_mode_and_a_choice_is_honoured_when_listed() {
        let list = tv();
        assert_eq!(pick(&list, None), Some(0));
        assert_eq!(pick(&list, Some(DisplayMode::new(1920, 1080, 50))), Some(4));
        assert_eq!(
            pick(&list, Some(DisplayMode::new(1920, 1080, 60))),
            Some(1),
            "the progressive entry, never 1080i"
        );
        // A mode the screen no longer lists (another TV on the same screen) falls back.
        assert_eq!(pick(&list, Some(DisplayMode::new(2560, 1440, 60))), Some(0));
    }

    #[test]
    fn without_a_preferred_flag_the_first_progressive_mode_wins() {
        let list = vec![
            l(1920, 1080, 60, false, true),
            l(1280, 720, 60, false, false),
        ];
        assert_eq!(preferred(&list), Some(1));
        assert_eq!(preferred(&[]), None);
        assert_eq!(pick(&[], None), None);
    }
}
