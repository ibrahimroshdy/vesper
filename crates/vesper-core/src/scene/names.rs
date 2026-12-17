//! Names that came from somewhere else (machines, checks, alerts, cities) in the room there is:
//! smaller first, then on another line, then with parts of the middle left out. Whole parts
//! only, and never dots for what is missing.

use super::Ctx;
use crate::font::Face;

/// A name in its parts, each with the separator after it: at spaces and punctuation, and where
/// a capital follows a small letter ("KubeMemoryOvercommit").
fn parts(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut last) = (0, ' ');
    for (i, c) in name.char_indices() {
        let sep = |c: char| matches!(c, ' ' | '-' | '.' | '_' | '/' | ':');
        if i > from && (sep(last) && !sep(c) || last.is_lowercase() && c.is_uppercase()) {
            out.push(&name[from..i]);
            from = i;
        }
        last = c;
    }
    out.push(&name[from..]);
    out
}

/// `parts` on at most `lines` lines of `width`, or `None` when they need more.
fn lay(
    cx: &mut Ctx,
    face: Face,
    size: f32,
    width: f32,
    lines: usize,
    parts: &[&str],
) -> Option<Vec<String>> {
    let mut out = vec![String::new()];
    for part in parts {
        let line = out.last_mut()?;
        let tried = format!("{line}{part}");
        let fits =
            |cx: &mut Ctx, s: &str| cx.cv.measure(cx.fonts, face, size, 0.0, s.trim_end()) <= width;
        if fits(cx, &tried) {
            *line = tried;
        } else if line.is_empty() || out.len() == lines || !fits(cx, part) {
            return None;
        } else {
            out.push(part.to_string());
        }
    }
    Some(out.iter().map(|l| l.trim_end().to_string()).collect())
}

/// A label of words cut after some of them, less what would dangle: a bracket never closed, and
/// the short words that led on to what is gone ("Backup to the box in a").
fn clipped(mut words: &str) -> &str {
    const JOINING: [&str; 14] = [
        "a", "an", "and", "at", "by", "for", "from", "in", "of", "on", "or", "the", "to", "with",
    ];
    if let Some(i) = words.rfind('(').filter(|i| !words[*i..].contains(')')) {
        words = &words[..i];
    }
    loop {
        words = words.trim_end_matches([' ', ',']);
        match words.rsplit_once(' ') {
            Some((head, last)) if JOINING.contains(&last) => words = head,
            _ => return words,
        }
    }
}

/// `name` in `width`: from `max` down to `min` on one line, else whole on up to `lines` lines at
/// 24 or less, else at `min` without its end (a label of words) or some of its middle (a name
/// like "node-a-b-01", whose end tells it from the next), still telling it from `others`.
/// Returns the size and the lines.
#[allow(clippy::too_many_arguments)]
pub(super) fn fit(
    cx: &mut Ctx,
    face: Face,
    (max, min): (f32, f32),
    width: f32,
    lines: usize,
    name: &str,
    others: &[String],
) -> (f32, Vec<String>) {
    let name = &*cx.fonts.shown(name);
    let one = cx.fit_size(face, max, min, 0.0, width, name);
    if cx.cv.measure(cx.fonts, face, one, 0.0, name) <= width {
        return (one, vec![name.to_string()]);
    }
    let all = parts(name);
    if lines > 1 {
        for size in [24.0f32.min(max).max(min), min] {
            if let Some(out) = lay(cx, face, size, width, lines, &all) {
                return (size, out);
            }
        }
    }
    for apart in [true, false] {
        for kept in (1..all.len()).rev().filter(|_| name.contains(' ')) {
            let head = all[..kept].concat();
            let head = clipped(&head);
            if head.is_empty() || apart && others.iter().any(|o| o.starts_with(head)) {
                continue;
            }
            if let Some(out) = lay(cx, face, min, width, lines, &parts(head)) {
                return (min, out);
            }
        }
        for kept in (1..all.len()).rev() {
            for tail in 1..=kept {
                let (head, end) = (&all[..kept - tail], &all[all.len() - tail..]);
                let (h, e) = (head.concat(), end.concat());
                if apart && others.iter().any(|o| o.starts_with(&h) && o.ends_with(&e)) {
                    continue;
                }
                if let Some(out) = lay(cx, face, min, width, lines, &[head, end].concat()) {
                    return (min, out);
                }
            }
        }
    }
    // One endless part: as many of its letters as there is room for.
    let mut out = super::wrap(cx, face, min, width, name);
    out.truncate(lines);
    (min, out)
}

#[cfg(test)]
mod tests {
    use super::{clipped, parts};

    #[test]
    fn a_name_comes_apart_where_it_was_put_together() {
        for (name, want) in [
            ("raspberrypi-livingroom-01", "raspberrypi- livingroom- 01"),
            ("ip-10-0.eu.internal", "ip- 10- 0. eu. internal"),
            ("KubeMemoryOvercommit", "Kube Memory Overcommit"),
            ("a_b", "a_ b"),
            ("one", "one"),
            ("", ""),
        ] {
            assert_eq!(parts(name).join(" "), want);
        }
        assert_eq!(
            parts("Home Assistant (den)"),
            ["Home ", "Assistant ", "(den)"]
        );
    }

    #[test]
    fn a_label_cut_short_ends_on_a_word_that_means_something() {
        assert_eq!(clipped("Backup to the box in a "), "Backup to the box");
        assert_eq!(clipped("Home Assistant (living "), "Home Assistant");
        assert_eq!(clipped("Home Assistant (den) "), "Home Assistant (den)");
        assert_eq!(clipped("DNS "), "DNS");
    }
}
