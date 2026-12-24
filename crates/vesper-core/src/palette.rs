//! The signal palette: flat colour fields like transit signage. See `Palette`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Linear blend towards `other`, `t` in 0..=1.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(l(self.0, other.0), l(self.1, other.1), l(self.2, other.2))
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(self.0) + 0.7152 * ch(self.1) + 0.0722 * ch(self.2)
    }

    /// WCAG contrast ratio.
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// The signal palette: flat colour fields like transit signage, following the sun at the local
/// time. By day: saturated fields with black text. At night: genuinely dark, warm "ember" fields
/// (browns, deep red, deep amber; no blue light) with warm cream text. The two are blended through
/// dusk; the text flips from black to cream at the midpoint so it never sits mid-grey on a mid-tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The big neutral field (Now's background, cards).
    pub paper: Rgb,
    /// The darkest fill: the top and bottom bars, black blocks.
    pub black: Rgb,
    /// Text and line work on fields (black by day, warm cream at night).
    pub ink: Rgb,
    /// Text on black, blue and red blocks.
    pub white: Rgb,
    /// Secondary text.
    pub mute: Rgb,
    pub yellow: Rgb,
    pub amber: Rgb,
    pub red: Rgb,
    pub blue: Rgb,
    pub sky: Rgb,
    pub pink: Rgb,
    pub green: Rgb,
    /// Land on the map, and the lit part of the day bar.
    pub land: Rgb,
    /// A bright accent for text and marks on black (yellow by day, soft amber at night).
    pub accent: Rgb,
    /// Chart bars on the paper field (sky blue by day, warm amber-brown at night).
    pub bar: Rgb,
    /// A hot mark on a field: red by day, warm amber at night (red on dark brown disappears).
    pub hot: Rgb,
    /// Filled meters: black by day, soft amber at night (cream bars would glare).
    pub fill: Rgb,
    /// A small status mark that must be seen on any field: green by day, soft green at night.
    pub ok: Rgb,
    /// A calendar feed's marker, by `MarkerColour` (in `MarkerColour::ALL`'s order): small
    /// solid squares, always drawn on `black`, where each clears 3:1 at every hour (W18).
    pub markers: [Rgb; 8],
    /// How bright a photo is drawn, in percent: 100 by day, 50 in the warm night, 35 in the deep
    /// night, smooth through dusk (decisions W32): dimmer at night, never dark.
    pub photo: u8,
}

/// Which look the screen wears. `Auto` follows the sun at the local time; the others pin it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Auto,
    Day,
    /// Dark, warm "ember".
    Night,
    /// Full dark for night owls: nearly black, dim amber text.
    Deep,
}

impl From<vesper_types::ThemeChoice> for Theme {
    fn from(t: vesper_types::ThemeChoice) -> Self {
        use vesper_types::ThemeChoice as C;
        match t {
            C::Auto => Theme::Auto,
            C::Day => Theme::Day,
            C::Night => Theme::Night,
            C::Deep => Theme::Deep,
        }
    }
}

impl From<Theme> for vesper_types::ThemeChoice {
    fn from(t: Theme) -> Self {
        use vesper_types::ThemeChoice as C;
        match t {
            Theme::Auto => C::Auto,
            Theme::Day => C::Day,
            Theme::Night => C::Night,
            Theme::Deep => C::Deep,
        }
    }
}

impl Theme {
    pub fn parse(s: &str) -> Option<Theme> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(Theme::Auto),
            "day" => Some(Theme::Day),
            "night" => Some(Theme::Night),
            "deep" | "dark" => Some(Theme::Deep),
            _ => None,
        }
    }

    /// The solar elevation that produces this look (the real one for `Auto`).
    pub fn elevation(self, real: f64) -> f64 {
        match self {
            Theme::Auto => real,
            Theme::Day => 90.0,
            Theme::Night => -8.0,
            Theme::Deep => -30.0,
        }
    }
}

impl Palette {
    /// A layout's poster colour at this hour.
    pub fn poster(&self, p: vesper_types::Poster) -> Rgb {
        use vesper_types::Poster as P;
        match p {
            P::Yellow => self.yellow,
            P::Amber => self.amber,
            P::Red => self.red,
            P::Blue => self.blue,
            P::Sky => self.sky,
            P::Pink => self.pink,
            P::Green => self.green,
            P::Paper => self.paper,
        }
    }

    /// `fg` on `bg` if it reads there at full strength (4.5:1), else ink or white, whichever
    /// reads: for text whose colour is a signal (a price's rise in green, a fall in red) that
    /// the palette cannot carry at every hour. By day the signal colours keep their colour.
    pub fn legible(&self, fg: Rgb, bg: Rgb) -> Rgb {
        if bg.contrast(fg) >= 4.5 {
            fg
        } else if bg.contrast(self.ink) >= bg.contrast(self.white) {
            self.ink
        } else {
            self.white
        }
    }

    /// The dimmest grey between the black bar and its white that still reads on the bar
    /// (4.5:1): for words that should be there but not call out (the running version).
    pub fn quiet_on_black(&self) -> Rgb {
        (0..=100)
            .map(|i| self.black.mix(self.white, i as f32 / 100.0))
            .find(|c| self.black.contrast(*c) >= 4.5)
            .unwrap_or(self.white)
    }

    /// Full daylight.
    pub fn signal() -> Palette {
        Palette::at(90.0)
    }

    /// 1.0 in full day (sun above +6°), 0.0 in full night (below −4°), smooth between.
    pub fn day_factor(elevation: f64) -> f32 {
        let t = ((elevation + 4.0) / 10.0).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t)) as f32
    }

    /// 0.0 until the sun is 8° down (the warm night), 1.0 from 14° down (full dark).
    pub fn deep_factor(elevation: f64) -> f32 {
        let t = ((-8.0 - elevation) / 6.0).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t)) as f32
    }

    pub fn at(elevation: f64) -> Palette {
        let d = Palette::day_factor(elevation);
        let k = Palette::deep_factor(elevation);
        // day ↔ ember by the sun, then ember → deep as the night goes on.
        let f = |deep: (u8, u8, u8), night: (u8, u8, u8), day: (u8, u8, u8)| {
            let ember = Rgb(night.0, night.1, night.2).mix(Rgb(day.0, day.1, day.2), d);
            ember.mix(Rgb(deep.0, deep.1, deep.2), k)
        };
        // The text flips at the midpoint of dusk.
        let light_text = d < 0.46;
        let pick = |deep: (u8, u8, u8), night: (u8, u8, u8), day: (u8, u8, u8)| {
            if light_text {
                Rgb(night.0, night.1, night.2).mix(Rgb(deep.0, deep.1, deep.2), k)
            } else {
                Rgb(day.0, day.1, day.2)
            }
        };
        let night_photo = 0.5 + (0.35 - 0.5) * k;
        Palette {
            photo: ((night_photo + (1.0 - night_photo) * d) * 100.0).round() as u8,
            paper: f((0x12, 0x0C, 0x07), (0x1E, 0x14, 0x0C), (0xF3, 0xF0, 0xE8)),
            black: f((0x04, 0x02, 0x01), (0x07, 0x04, 0x02), (0x0B, 0x0B, 0x0C)),
            ink: pick((0xB9, 0x87, 0x50), (0xF1, 0xD6, 0xAE), (0x0B, 0x0B, 0x0C)),
            white: f((0xB4, 0x84, 0x4E), (0xEB, 0xCF, 0xA6), (0xFF, 0xFF, 0xFF)),
            mute: pick((0xB4, 0x84, 0x4E), (0xEA, 0xCB, 0x9B), (0x3B, 0x3B, 0x3F)),
            yellow: f((0x35, 0x1F, 0x00), (0x7A, 0x4F, 0x00), (0xFF, 0xD4, 0x00)),
            amber: f((0x40, 0x20, 0x00), (0x8C, 0x4A, 0x00), (0xFF, 0xA8, 0x00)),
            red: f((0x50, 0x0A, 0x0E), (0x8E, 0x15, 0x19), (0xC9, 0x16, 0x1C)),
            blue: f((0x26, 0x0C, 0x12), (0x4A, 0x1A, 0x24), (0x1A, 0x39, 0xFF)),
            sky: f((0x1C, 0x12, 0x09), (0x3C, 0x2A, 0x18), (0xA9, 0xCC, 0xFF)),
            pink: f((0x26, 0x12, 0x0E), (0x4A, 0x24, 0x20), (0xFF, 0xB8, 0xD1)),
            green: f((0x0C, 0x2A, 0x14), (0x1F, 0x5A, 0x2E), (0x13, 0xC0, 0x60)),
            land: f((0x36, 0x28, 0x18), (0x68, 0x50, 0x36), (0xF3, 0xF0, 0xE8)),
            accent: f((0xB8, 0x82, 0x38), (0xD9, 0xA0, 0x4A), (0xFF, 0xD4, 0x00)),
            bar: f((0x6A, 0x46, 0x1E), (0xB0, 0x78, 0x30), (0x6E, 0x9B, 0xE6)),
            hot: pick((0xB8, 0x82, 0x38), (0xE8, 0xA8, 0x50), (0xC9, 0x16, 0x1C)),
            fill: pick((0xA8, 0x74, 0x30), (0xC4, 0x8A, 0x3C), (0x0B, 0x0B, 0x0C)),
            ok: pick((0x3A, 0x9C, 0x5E), (0x4C, 0xC9, 0x7C), (0x04, 0x5A, 0x28)),
            // Bright and clear by day; softer and warmer through the night, still well clear of
            // the black they sit on (each about 4.4:1 or more at its dimmest, deep night).
            markers: [
                f((0x5A, 0x79, 0xB0), (0x73, 0x93, 0xD2), (0x4C, 0x8D, 0xFF)), // blue
                f((0xB8, 0x74, 0x2E), (0xDA, 0x8A, 0x3A), (0xFF, 0x8A, 0x1F)), // orange
                f((0x4B, 0x8F, 0x59), (0x5F, 0xAD, 0x6E), (0x1F, 0xC4, 0x6A)), // green
                f((0xB0, 0x64, 0x7F), (0xD5, 0x7D, 0x9E), (0xFF, 0x6F, 0xB0)), // pink
                f((0xB3, 0x94, 0x33), (0xD9, 0xB4, 0x40), (0xFF, 0xD8, 0x1A)), // yellow
                f((0x86, 0x70, 0xA8), (0x9F, 0x86, 0xC8), (0xA9, 0x7B, 0xFF)), // purple
                f((0x47, 0x91, 0x8A), (0x59, 0xB0, 0xA7), (0x1F, 0xC9, 0xC0)), // teal
                f((0xBA, 0x54, 0x4D), (0xDC, 0x61, 0x59), (0xFF, 0x4A, 0x4A)), // red
            ],
        }
    }

    /// The message card's field and its text (W23): amber, the screen's colour for "look at
    /// this", with the ink every other field carries. Both clear the text floor at every hour
    /// (`every_text_pairing_clears_its_floor_at_every_hour`).
    pub fn message(&self) -> (Rgb, Rgb) {
        (self.amber, self.ink)
    }

    /// A calendar feed's marker colour at this hour.
    pub fn marker(&self, c: vesper_types::MarkerColour) -> Rgb {
        let i = vesper_types::MarkerColour::ALL
            .iter()
            .position(|m| *m == c)
            .unwrap_or(0);
        self.markers[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every (background, text) pair the screen draws.
    fn pairs(p: &Palette) -> Vec<(&'static str, Rgb, Rgb)> {
        vec![
            ("ink on paper", p.paper, p.ink),
            ("mute on paper", p.paper, p.mute),
            ("ink on yellow", p.yellow, p.ink),
            ("ink on amber", p.amber, p.ink),
            ("ink on sky", p.sky, p.ink),
            ("ink on pink", p.pink, p.ink),
            ("ink on green", p.green, p.ink),
            ("ink on land", p.land, p.ink),
            ("mute on yellow", p.yellow, p.mute),
            ("mute on sky", p.sky, p.mute),
            ("mute on pink", p.pink, p.mute),
            ("white on black", p.black, p.white),
            ("accent on black", p.black, p.accent),
            ("ok on paper", p.paper, p.ok),
            ("fill on paper", p.paper, p.fill),
            ("bar on paper", p.paper, p.bar),
            ("white on blue", p.blue, p.white),
            ("white on red", p.red, p.white),
            ("text on the message card", p.message().0, p.message().1),
        ]
    }

    /// Daylight and deep night hold the full floor; the brief dusk crossfade holds a relaxed 2:1 floor (large bold text; the
    /// dusk lasts about ten minutes and every glyph is 22+ design units, bold).
    #[test]
    fn every_text_pairing_clears_its_floor_at_every_hour() {
        for el in (-90..=90).step_by(1) {
            let d = Palette::day_factor(el as f64);
            let floor = if !(0.02..=0.98).contains(&d) {
                4.5
            } else {
                2.0
            };
            let p = Palette::at(el as f64);
            for (name, bg, fg) in pairs(&p) {
                // Bars and status marks are decorative (their numbers and names are text); in
                // the dusk crossfade they only need to stay distinguishable.
                let decorative = matches!(name, "ok on paper" | "fill on paper" | "bar on paper");
                let floor = if decorative {
                    if floor < 4.5 {
                        1.0
                    } else {
                        2.2
                    }
                } else {
                    floor
                };
                let c = bg.contrast(fg);
                assert!(c >= floor, "{name} at {el}°: {c:.2} < {floor}");
            }
        }
    }

    /// A signal colour as text on paper (a market tile's change) reads at every hour, and keeps
    /// its colour in full daylight.
    #[test]
    fn signal_text_is_legible_at_every_hour() {
        for el in -90..=90 {
            let d = Palette::day_factor(el as f64);
            let floor = if (0.02..=0.98).contains(&d) { 2.0 } else { 4.5 };
            let p = Palette::at(el as f64);
            for (name, c) in [("ok", p.ok), ("red", p.red), ("hot", p.hot)] {
                let got = p.legible(c, p.paper);
                assert!(
                    p.paper.contrast(got) >= floor,
                    "{name} on paper at {el}: {:.2}",
                    p.paper.contrast(got)
                );
            }
        }
        let day = Palette::signal();
        assert_eq!(day.legible(day.red, day.paper), day.red);
        assert_eq!(day.legible(day.ok, day.paper), day.ok);
    }

    #[test]
    fn daylight_text_is_strong() {
        let p = Palette::signal();
        assert!(p.paper.contrast(p.ink) >= 12.0);
        assert!(p.yellow.contrast(p.ink) >= 10.0);
        assert!(p.green.contrast(p.ink) >= 7.0);
        assert!(p.red.contrast(p.white) >= 5.5);
    }

    #[test]
    fn night_is_dark_and_warm() {
        let n = Palette::at(-30.0);
        let d = Palette::at(45.0);
        for (name, c) in [
            ("paper", n.paper),
            ("yellow", n.yellow),
            ("sky", n.sky),
            ("pink", n.pink),
            ("green", n.green),
            ("amber", n.amber),
            ("blue", n.blue),
        ] {
            assert!(c.luminance() < 0.12, "{name} is too bright at night: {c:?}");
            // Warm: red leads blue (green is the one semantic exception, but blue still trails it).
            assert!(
                c.2 <= c.0 || name == "green" && c.2 < c.1,
                "{name} has more blue than red at night: {c:?}"
            );
        }
        assert!(n.ink.2 < n.ink.0, "night text is warm cream, not white");
        assert!(n.paper.luminance() < d.paper.luminance() * 0.1);
    }

    #[test]
    fn deep_night_is_nearly_black_and_dimmer_than_the_warm_night() {
        let (night, deep) = (Palette::at(-8.0), Palette::at(-30.0));
        for (name, c) in [
            ("paper", deep.paper),
            ("yellow", deep.yellow),
            ("sky", deep.sky),
            ("pink", deep.pink),
            ("green", deep.green),
            ("amber", deep.amber),
            ("blue", deep.blue),
            ("land", deep.land),
        ] {
            assert!(
                c.luminance() < 0.05,
                "{name} is too bright in deep night: {c:?}"
            );
        }
        assert!(
            deep.ink.luminance() < night.ink.luminance() * 0.6,
            "deep text is dimmer"
        );
        assert!(deep.ink.luminance() < 0.4, "and never glaring");
        assert!(deep.paper.luminance() < night.paper.luminance());
    }

    #[test]
    fn themes_cross_the_wire_both_ways() {
        for t in [Theme::Auto, Theme::Day, Theme::Night, Theme::Deep] {
            let c: vesper_types::ThemeChoice = t.into();
            assert_eq!(Theme::from(c), t);
        }
    }

    #[test]
    fn themes_pin_the_look() {
        assert_eq!(Theme::parse("DEEP"), Some(Theme::Deep));
        assert_eq!(Theme::parse("nope"), None);
        assert_eq!(Palette::at(Theme::Day.elevation(-50.0)), Palette::signal());
        assert!(Palette::at(Theme::Deep.elevation(80.0)).paper.luminance() < 0.02);
    }

    #[test]
    fn it_eases_through_dusk_without_jumps_in_the_fields() {
        let mut prev = Palette::at(-20.0).paper;
        for i in 0..=400 {
            let el = -20.0 + i as f64 * 0.1;
            let c = Palette::at(el).paper;
            let d = (c.0 as i32 - prev.0 as i32)
                .abs()
                .max((c.1 as i32 - prev.1 as i32).abs());
            assert!(d <= 5, "paper jumps by {d} at {el}°");
            prev = c;
        }
    }
}
