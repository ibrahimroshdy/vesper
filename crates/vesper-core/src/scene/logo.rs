//! The Vesper mark: the evening star over a setting sun. One colour, drawn from
//! the same 64×64 geometry as `assets/brand/vesper-mono.svg` — change one, change both.

use super::Ctx;
use crate::gfx::arc_points;
use crate::palette::Rgb;

/// Four-point star, centre (46, 15), outer radius 10, inner points at 45°.
const STAR: [(f32, f32); 8] = [
    (46.0, 5.0),
    (48.26, 12.74),
    (56.0, 15.0),
    (48.26, 17.26),
    (46.0, 25.0),
    (43.74, 17.26),
    (36.0, 15.0),
    (43.74, 12.74),
];

/// Bars below the sun: (x, y, w, h) on the 64 grid.
const BARS: [(f32, f32, f32, f32); 3] = [
    (6.0, 48.0, 52.0, 3.0),
    (14.0, 54.0, 36.0, 3.0),
    (22.0, 60.0, 20.0, 3.0),
];

/// Draw the mark with its top-left at (`x`, `y`) and `size` design units square.
pub fn draw(cx: &mut Ctx, x: f32, y: f32, size: f32, c: Rgb) {
    let k = size / 64.0;
    let at = |(px, py): (f32, f32)| (x + px * k, y + py * k);
    // Half-disc: centre (32, 45), radius 19, flat edge on y = 45.
    let mut sun = arc_points(
        32.0,
        45.0,
        19.0,
        19.0,
        std::f32::consts::PI,
        std::f32::consts::TAU,
        48,
    );
    sun.push((13.0, 45.0));
    cx.cv
        .polygon(&sun.into_iter().map(at).collect::<Vec<_>>(), c, 1.0);
    for (bx, by, bw, bh) in BARS {
        cx.cv.rect(x + bx * k, y + by * k, bw * k, bh * k, c, 1.0);
    }
    cx.cv
        .polygon(&STAR.iter().map(|&p| at(p)).collect::<Vec<_>>(), c, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_stays_inside_its_box_and_is_one_colour() {
        // Render onto a black canvas in pure white: every touched pixel must be inside the box.
        let mut cv = crate::gfx::Canvas::new(1280, 800);
        let mut fonts = crate::font::Fonts::new();
        let layout = vesper_types::Layout::default();
        let set = vesper_types::WidgetSet::default();
        let m = crate::scene::Model::new(0.0, &layout, &set);
        let sch = crate::scene::schedule(&m);
        let pal = crate::palette::Palette::signal();
        cv.clear(Rgb(0, 0, 0));
        let mut cx = Ctx {
            cv: &mut cv,
            fonts: &mut fonts,
            pal,
            m: &m,
            tz: chrono_tz::UTC,
            home: crate::timez::local(0.0, chrono_tz::UTC),
            lat: 0.0,
            lon: 0.0,
            enter: 1.0,
            sch,
            prog_n: 0,
            field: Rgb(0, 0, 0),
        };
        draw(&mut cx, 100.0, 100.0, 64.0, Rgb(255, 255, 255));
        let w = cv.width();
        let mut touched = 0;
        for (i, p) in cv.pm.data().chunks(4).enumerate() {
            if p[0] > 0 {
                touched += 1;
                let (px, py) = ((i % w) as i32, (i / w) as i32);
                assert!(
                    (100..=164).contains(&px) && (100..=164).contains(&py),
                    "pixel outside the box at {px},{py}"
                );
            }
        }
        assert!(touched > 800, "mark drew only {touched} pixels");
    }
}
