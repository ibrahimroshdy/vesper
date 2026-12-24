//! Text. Inter (OFL, a screen-first face with clear numerals) in three weights,
//! rasterised with fontdue into a glyph cache and blended straight into the canvas.
//! The face is proportional, so digits are laid out on a fixed cell (tabular): a clock or a
//! meter never jiggles from one second to the next.

use fontdue::{Font, FontSettings};
use std::borrow::Cow;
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

/// Whether the screen can draw `c`: a plain space, or a visible character that every embedded
/// weight has a glyph for (the fonts are Inter's Latin subset, so most of Western Europe's
/// letters, not emoji, Arabic or CJK). The hub refuses a message with any other (W23), so the
/// screen never draws an empty box where a letter should be.
pub fn can_draw(c: char) -> bool {
    use std::sync::OnceLock;
    static FACES: OnceLock<[Font; 3]> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        [MEDIUM, BOLD, BLACK]
            .map(|b| Font::from_bytes(b, FontSettings::default()).expect("embedded font parses"))
    });
    all_have(faces.each_ref(), c)
}

/// `can_draw`, asked of these three faces.
fn all_have(faces: [&Font; 3], c: char) -> bool {
    c == ' '
        || !(c.is_control() || c.is_whitespace() || invisible(c))
            && faces.iter().all(|f| f.has_glyph(c))
}

/// The characters of `text` the screen cannot draw (`can_draw`), each once, in the order they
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

/// Every character the screen can draw (`can_draw`), in code point order: what a message may hold.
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

/// The base letters of the Latin letters with accents, by code point: U+0100 to U+017F, U+0180 to
/// U+024F and U+1E00 to U+1EFF. A dot has none (`plain` knows the few that are two letters).
const BASE_0100: &str = "\
    AaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIi..JjKkkLlLlLl.\
    .LlNnNnNn.NnOoOoOo..RrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZzs";
const BASE_0180: &str = "\
    bBBb..OCcDDDd.EEEFfG..IIKkl..NnOOo..Pp.....tTtTUu.VYyZz.........\
    .............AaIiOoUuUuUuUuUueAaAa..GgGgKkOoOo..j...Gg..NnAa....\
    AaAaEeEeIiIiOoOoRrRrUuUuSsTt..HhNd..ZzAaEeOoOoOoOoYylntj..ACcLTs\
    z..BU.EeJjQqRrYy";
const BASE_1E00: &str = "\
    AaBbBbBbCcDdDdDdDdDdEeEeEeEeEeFfGgHhHhHhHhHhIiIiKkKkKkLlLlLlLlMm\
    MmMmNnNnNnNnOoOoOoOoPpPpRrRrRrRrSsSsSsSsSsTtTtTtTtUuUuUuUuUuVvVv\
    WwWwWwWwWwXxXxYyZzZzZzhtwya.ss..AaAaAaAaAaAaAaAaAaAaAaAaEeEeEeEe\
    EeEeEeEeIiIiOoOoOoOoOoOoOoOoOoOoOoOoUuUuUuUuUuUuUuYyYyYyYy..VvYy";

/// What stands for a character the fonts lack: a Latin letter's base letter, a typographic
/// sign's plain one. `None` for everything else (emoji, other scripts, marks on their own).
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'Ĳ' => "IJ",
        'ĳ' => "ij",
        'Ŀ' => "L",
        'ŀ' => "l",
        'ŉ' => "'n",
        'ẞ' => "SS",
        'ə' => "e",
        'Ǆ' => "DZ",
        'ǅ' => "Dz",
        'ǆ' => "dz",
        'Ǉ' => "LJ",
        'ǈ' => "Lj",
        'ǉ' => "lj",
        'Ǌ' => "NJ",
        'ǋ' => "Nj",
        'ǌ' => "nj",
        'Ǳ' => "DZ",
        'ǲ' => "Dz",
        'ǳ' => "dz",
        'Ǽ' | 'Ǣ' => "Æ",
        'ǽ' | 'ǣ' => "æ",
        'Ǿ' => "Ø",
        'ǿ' => "ø",
        '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2015}' => "-",
        '‛' => "'",
        '‟' => "\"",
        '→' | '➔' | '➜' | '➝' | '➞' => ">",
        '←' => "<",
        '№' => "No.",
        '℃' => "°C",
        '℉' => "°F",
        c if c.is_whitespace() => " ",
        c => {
            let (table, first) = match c {
                '\u{0100}'..='\u{017F}' => (BASE_0100, 0x0100),
                '\u{0180}'..='\u{024F}' => (BASE_0180, 0x0180),
                '\u{1E00}'..='\u{1EFF}' => (BASE_1E00, 0x1E00),
                _ => return None,
            };
            let i = (c as u32 - first) as usize;
            return table.get(i..=i).filter(|b| *b != ".");
        }
    })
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

    /// `text` as the screen draws it, so a reader never meets an empty box: a letter or sign the
    /// fonts lack as its plain one (`plain`), anything else left out with the spaces, brackets
    /// and separators it leaves behind. Text the fonts have comes back as it is, not copied.
    pub fn shown<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let has = |c| all_have([&self.medium, &self.bold, &self.black], c);
        if text.bytes().all(|b| matches!(b, b' '..=b'~')) || text.chars().all(has) {
            return Cow::Borrowed(text);
        }
        const JOINS: &[char] = &[',', ';', ':', '-', '–', '—', '/', '|', '&', '+'];
        let mut out = String::with_capacity(text.len());
        // Something was left out with only a space, an open bracket or nothing before it.
        let mut gap = false;
        for c in text.chars() {
            let mut own = [0; 4];
            let s: &str = if has(c) {
                c.encode_utf8(&mut own)
            } else if let Some(s) = plain(c) {
                s
            } else {
                gap |= out.is_empty() || out.ends_with([' ', '(', '[']);
                continue;
            };
            if gap {
                let end = out.trim_end().len();
                let last = out[..end].chars().next_back();
                if s == " " || s.starts_with(JOINS) && last.is_none_or(|l| JOINS.contains(&l)) {
                    continue;
                }
                if matches!((last, s), (Some('('), ")") | (Some('['), "]")) {
                    out.truncate(end - 1);
                    continue;
                }
                if matches!(s, "," | "." | ";" | ":" | "!" | "?" | ")" | "]") {
                    out.truncate(end);
                }
                gap = false;
            }
            out.push_str(s);
        }
        if gap {
            let end = out.trim_end_matches(|c| c == ' ' || JOINS.contains(&c));
            out.truncate(end.len());
        }
        Cow::Owned(out)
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
        let text = &*self.shown(text);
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
        let text = &*self.shown(text);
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

    /// What the screen draws for letters it has no glyph for: the base letter, a plain sign, or
    /// nothing with the spaces around it tidied.
    #[test]
    fn letters_the_fonts_lack_are_drawn_plainly_or_left_out() {
        let f = Fonts::new();
        for (text, drawn) in [
            ("Święto Niepodległości", "Swieto Niepodleglosci"),
            ("Łódź", "Lódz"),
            ("Příliš žluťoučký kůň", "Prílis zlutoucký kun"),
            ("İstanbul, Beyoğlu, Şişli", "Istanbul, Beyoglu, Sisli"),
            ("Ștefan și Ţară", "Stefan si Tara"),
            ("Győr, Hűvösvölgy", "Gyor, Huvösvölgy"),
            ("Đurđevdan, Čakovec", "Durdevdan, Cakovec"),
            ("Jāņi, Ąžuolas, Õhtu", "Jani, Azuolas, Õhtu"),
            ("Sinh nhật bà Nguyễn", "Sinh nhat bà Nguyen"),
            ("Ĳsselmeer, ǆep, ẞ", "IJsselmeer, dzep, SS"),
            (
                "Anniversaire de Zoë à Málaga",
                "Anniversaire de Zoë à Málaga",
            ),
            // Signs.
            ("Mon\u{2011}Fri\u{00A0}9\u{2009}am", "Mon-Fri 9 am"),
            ("CAI → LHR", "CAI > LHR"),
            // Left out, and no gap where it stood.
            ("🎂 Mia's birthday", "Mia's birthday"),
            ("Mia's 🎂 birthday", "Mia's birthday"),
            ("Mia's birthday 🎂🎉", "Mia's birthday"),
            ("👨\u{200D}👩\u{200D}👧 Family day", "Family day"),
            ("Party 🎂, then cake", "Party, then cake"),
            ("Dinner (晚餐) at 7", "Dinner at 7"),
            ("День рождения / Birthday", "Birthday"),
            ("Birthday - День рождения Ани", "Birthday"),
            ("Réunion\u{200B} de 9 h", "Réunion de 9 h"),
            ("عيد ميلاد سارة", ""),
            ("家庭聚餐", ""),
            ("Γιορτή", ""),
            ("🎂", ""),
            // Spacing the screen means is left alone.
            ("OFFLINE  12:15", "OFFLINE  12:15"),
        ] {
            assert_eq!(f.shown(text), drawn, "{text}");
            assert_eq!(missing(&f.shown(text)), Vec::<char>::new(), "{text}");
        }
    }

    /// Plain text is the screen's every second: it is drawn as it came, with nothing allocated.
    #[test]
    fn text_the_fonts_have_is_not_copied() {
        let f = Fonts::new();
        for s in ["12:30:45", "Feels like 21°", "Café crème, 12 €", ""] {
            assert!(matches!(f.shown(s), Cow::Borrowed(_)), "{s}");
        }
    }

    /// Every letter of the Latin blocks with accents becomes something the fonts have.
    #[test]
    fn the_table_of_base_letters_holds() {
        let f = Fonts::new();
        for c in ('\u{100}'..='\u{24F}').chain('\u{1E00}'..='\u{1EFF}') {
            let s = f.shown(c.encode_utf8(&mut [0; 4])).into_owned();
            assert!(s.chars().all(can_draw), "{c}: {s}");
            let lower = c.to_lowercase().next().unwrap();
            let l = f.shown(lower.encode_utf8(&mut [0; 4])).into_owned();
            if s.len() == 1 && l.len() == 1 {
                assert_eq!(s.to_lowercase(), l.to_lowercase(), "{c} and {lower}");
            }
        }
    }

    #[test]
    fn every_glyph_the_screen_uses_exists() {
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
