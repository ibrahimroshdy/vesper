//! Text. Inter (OFL, a screen-first face with clear numerals) in three weights,
//! rasterised with fontdue into a glyph cache and blended straight into the canvas.
//! The face is proportional, so digits are laid out on a fixed cell (tabular): a clock or a
//! meter never jiggles from one second to the next.

use fontdue::{Font, FontSettings};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Medium,
    Bold,
    Black,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

struct Glyph {
    xmin: i32,
    ymin: i32,
    w: usize,
    h: usize,
    advance: f32,
    cov: Vec<u8>,
}

/// The three weights, embedded.
const MEDIUM: &[u8] = include_bytes!("../assets/Inter-Medium.ttf");
const BOLD: &[u8] = include_bytes!("../assets/Inter-Bold.ttf");
const BLACK: &[u8] = include_bytes!("../assets/Inter-Black.ttf");

/// Format characters that draw nothing (zero-width spaces and joiners, direction marks, the byte
/// order mark): refused in a message, as a reader would see nothing where the sender put them.
pub fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

/// Whether the wall can draw `c`: a plain space, or a visible character that every embedded
/// weight has a glyph for (the fonts are Inter's Latin subset, so most of Western Europe's
/// letters, not emoji, Arabic or CJK). The hub refuses a message with any other (W23), so the
/// wall never draws an empty box where a letter should be.
pub fn can_draw(c: char) -> bool {
    use std::sync::OnceLock;
    static FACES: OnceLock<[Font; 3]> = OnceLock::new();
    if c == ' ' {
        return true;
    }
    if c.is_control() || c.is_whitespace() || invisible(c) {
        return false;
    }
    let faces = FACES.get_or_init(|| {
        [MEDIUM, BOLD, BLACK]
            .map(|b| Font::from_bytes(b, FontSettings::default()).expect("embedded font parses"))
    });
    faces.iter().all(|f| f.has_glyph(c))
}

/// The characters of `text` the wall cannot draw (`can_draw`), each once, in the order they
/// first appear.
pub fn missing(text: &str) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in text.chars() {
        if !can_draw(c) && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Every character the wall can draw (`can_draw`), in code point order: what a message may hold.
pub fn drawable() -> Vec<char> {
    let black = Font::from_bytes(BLACK, FontSettings::default()).expect("embedded font parses");
    let mut out: Vec<char> = black
        .chars()
        .keys()
        .copied()
        .filter(|c| can_draw(*c))
        .collect();
    out.sort_unstable();
    out
}

pub struct Fonts {
    medium: Font,
    bold: Font,
    black: Font,
    cache: HashMap<(Face, char, u32, bool), Glyph>,
}

impl Fonts {
    pub fn new() -> Self {
        let load =
            |b: &[u8]| Font::from_bytes(b, FontSettings::default()).expect("embedded font parses");
        Self {
            medium: load(MEDIUM),
            bold: load(BOLD),
            black: load(BLACK),
            cache: HashMap::new(),
        }
    }

    fn glyph(&mut self, face: Face, ch: char, px: f32, tab: bool) -> &Glyph {
        let key = (face, ch, (px * 4.0).round() as u32, tab);
        let font = match face {
            Face::Medium => &self.medium,
            Face::Bold => &self.bold,
            Face::Black => &self.black,
        };
        if let std::collections::hash_map::Entry::Vacant(e) = self.cache.entry(key) {
            let size = key.2 as f32 / 4.0;
            let (m, cov) = font.rasterize(ch, size);
            let (mut xmin, mut advance) = (m.xmin, m.advance_width);
            if tab && ch.is_ascii_digit() {
                // Tabular figures: every digit takes the width of a zero, centred in its cell.
                let zero = font.metrics('0', size).advance_width;
                xmin += ((zero - m.advance_width) / 2.0).round() as i32;
                advance = zero;
            }
            e.insert(Glyph {
                xmin,
                ymin: m.ymin,
                w: m.width,
                h: m.height,
                advance,
                cov,
            });
        }
        &self.cache[&key]
    }

    /// Advance width of `text` in pixels at `px`, with `tracking` extra pixels per glyph.
    pub fn measure(&mut self, face: Face, px: f32, tracking: f32, text: &str) -> f32 {
        let mut w = 0.0;
        let tab = text.contains(':');
        for ch in text.chars() {
            w += self.glyph(face, ch, px, tab).advance + tracking;
        }
        w
    }

    /// Composite `text` into an opaque RGBA buffer (`stride` pixels per row),
    /// baseline at `y`, colour `rgb` at opacity `alpha` (0..=1). Returns the
    /// pixel width drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        buf: &mut [u8],
        width: usize,
        height: usize,
        face: Face,
        px: f32,
        tracking: f32,
        anchor: Anchor,
        x: f32,
        y: f32,
        rgb: (u8, u8, u8),
        alpha: f32,
        text: &str,
    ) -> f32 {
        let total = self.measure(face, px, tracking, text);
        let mut pen = match anchor {
            Anchor::Left => x,
            Anchor::Center => x - total / 2.0,
            Anchor::Right => x - total,
        };
        let tab = text.contains(':');
        for ch in text.chars() {
            let g = self.glyph(face, ch, px, tab);
            let gx = (pen + g.xmin as f32).round() as i32;
            let gy = (y - g.ymin as f32 - g.h as f32).round() as i32;
            for row in 0..g.h {
                let py = gy + row as i32;
                if py < 0 || py >= height as i32 {
                    continue;
                }
                for col in 0..g.w {
                    let c = g.cov[row * g.w + col];
                    if c == 0 {
                        continue;
                    }
                    let pxx = gx + col as i32;
                    if pxx < 0 || pxx >= width as i32 {
                        continue;
                    }
                    let a = (c as f32 / 255.0) * alpha;
                    let i = (py as usize * width + pxx as usize) * 4;
                    buf[i] = (buf[i] as f32 + (rgb.0 as f32 - buf[i] as f32) * a).round() as u8;
                    buf[i + 1] =
                        (buf[i + 1] as f32 + (rgb.1 as f32 - buf[i + 1] as f32) * a).round() as u8;
                    buf[i + 2] =
                        (buf[i + 2] as f32 + (rgb.2 as f32 - buf[i + 2] as f32) * a).round() as u8;
                }
            }
            pen += g.advance + tracking;
        }
        total
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_digits_are_tabular() {
        let mut f = Fonts::new();
        let a = f.measure(Face::Black, 100.0, 0.0, "00:00");
        let b = f.measure(Face::Black, 100.0, 0.0, "11:11");
        let c = f.measure(Face::Black, 100.0, 0.0, "17:89");
        assert!((a - b).abs() < 0.01 && (a - c).abs() < 0.01, "{a} {b} {c}");
    }

    #[test]
    fn draw_marks_pixels_and_stays_inside_the_buffer() {
        let mut f = Fonts::new();
        let (w, h) = (64usize, 32usize);
        let mut buf = vec![0u8; w * h * 4];
        f.draw(
            &mut buf,
            w,
            h,
            Face::Bold,
            20.0,
            0.0,
            Anchor::Left,
            2.0,
            24.0,
            (255, 255, 255),
            1.0,
            "Hi",
        );
        assert!(buf.iter().any(|&b| b > 0));
        f.draw(
            &mut buf,
            w,
            h,
            Face::Bold,
            20.0,
            0.0,
            Anchor::Left,
            60.0,
            40.0,
            (255, 255, 255),
            1.0,
            "overflow",
        );
    }

    /// What a message may say: Latin letters with their accents, the euro, typographic quotes
    /// and dashes; never an emoji, another script, a control character or an invisible one.
    #[test]
    fn a_message_can_carry_latin_text_and_nothing_the_fonts_lack() {
        for s in [
            "Dinner's ready",
            "Café crème, 12 € à 18:30",
            "Straße “Nord” – Tür offen",
            "Ærø, Ørsted, Åland, Œuvre",
            "100% done! (5/5) @home #1 & more?",
        ] {
            assert_eq!(missing(s), Vec::<char>::new(), "{s}");
        }
        assert_eq!(missing("Door open 🚪🚪 done ✓"), vec!['🚪', '✓']);
        assert_eq!(missing("مرحبا"), vec!['م', 'ر', 'ح', 'ب', 'ا']);
        assert_eq!(missing("a\tb\nc"), vec!['\t', '\n']);
        assert_eq!(missing("zero\u{200B}width"), vec!['\u{200B}']);
        assert!(
            !can_draw('\u{00A0}'),
            "a no-break space is whitespace, made a space first"
        );
        assert!(can_draw(' '));
    }

    #[test]
    fn every_glyph_the_wall_uses_exists() {
        let mut f = Fonts::new();
        for ch in
            "0123456789:.,-+%°—−/ ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz".chars()
        {
            for face in [Face::Medium, Face::Bold, Face::Black] {
                let g = f.glyph(face, ch, 40.0, false);
                if ch != ' ' {
                    assert!(g.w > 0 && g.h > 0, "missing glyph {ch:?}");
                }
            }
        }
    }
}
