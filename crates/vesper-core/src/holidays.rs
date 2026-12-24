//! Holidays: the Christian dates worked out here (both Easters, both Christmases), the five
//! Islamic days by their Hijri date, and how lists from several sources and countries become one
//! (spec 2026-11-12-vesper-your-calendar). The hub assembles a screen's list with these; the screen
//! only draws it.

use vesper_types::{date_of, day_number, Holiday, HolidayKind};

/// Western Easter Sunday, (month, day): the anonymous Gregorian algorithm (Meeus, Jones,
/// Butcher).
pub fn western_easter(y: i32) -> (u32, u32) {
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    (month as u32, day as u32)
}

/// Orthodox Easter Sunday as a Gregorian (month, day): Meeus's Julian algorithm, then the 13 days
/// between the calendars (right from 1900 to 2099).
pub fn orthodox_easter(y: i32) -> (u32, u32) {
    let a = y % 4;
    let b = y % 7;
    let c = y % 19;
    let d = (19 * c + 15) % 30;
    let e = (2 * a + 4 * b - d + 34) % 7;
    let month = (d + e + 114) / 31;
    let day = (d + e + 114) % 31 + 1;
    let julian = day_number(&format!("{y:04}-{month:02}-{day:02}")).unwrap_or(0);
    let g = date_of(julian + 13);
    (g[5..7].parse().unwrap_or(0), g[8..10].parse().unwrap_or(0))
}

fn christian_day(y: i32, (m, d): (u32, u32), name: &str) -> Holiday {
    Holiday {
        date: format!("{y:04}-{m:02}-{d:02}"),
        days: 1,
        name: name.into(),
        kind: HolidayKind::Christian,
        countries: Vec::new(),
        exchange: None,
        expected: false,
    }
}

/// A year's Christian days, in date order: Coptic Christmas (7 January), Easter, Orthodox Easter
/// (one "Easter" when they fall on the same Sunday), Christmas (25 December).
pub fn christian(y: i32) -> Vec<Holiday> {
    let (w, o) = (western_easter(y), orthodox_easter(y));
    let mut out = vec![christian_day(y, (1, 7), "Coptic Christmas")];
    out.push(christian_day(y, w, "Easter"));
    if o != w {
        out.push(christian_day(y, o, "Orthodox Easter"));
    }
    out.push(christian_day(y, (12, 25), "Christmas"));
    out.sort_by(|a, b| a.date.cmp(&b.date));
    out
}

/// The Islamic days shown, by Hijri (day, month), with their names.
pub const ISLAMIC: [(u32, u32, &str); 5] = [
    (1, 9, "Ramadan begins"),
    (1, 10, "Eid al-Fitr"),
    (10, 12, "Eid al-Adha"),
    (1, 1, "Islamic New Year"),
    (12, 3, "Mawlid an-Nabi"),
];

/// The Hijri year a Gregorian date falls in, by the tabular Islamic calendar (it can be a day or
/// two off the observed calendar near the new year, so the hub asks for this year and the next).
pub fn hijri_year(date: &str) -> i64 {
    // Days since 1 Muharram 1 AH (Julian day number 1948440), then 30 years of 10631 days.
    let days = day_number(date).unwrap_or(0) + 2_440_588 - 1_948_440;
    (30 * days + 10_646).div_euclid(10_631)
}

/// What occasion a holiday's name is, so the same day from two sources is told apart from a
/// different day: Christmas, Easter, the Eids, Ramadan, the Islamic new year, the Mawlid.
fn occasion(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n.contains("christmas") {
        Some("christmas")
    } else if n.contains("easter") {
        Some("easter")
    } else if n.contains("adha") {
        Some("adha")
    } else if n.contains("fitr") {
        Some("fitr")
    } else if n.contains("ramadan") {
        Some("ramadan")
    } else if n.contains("new year") && (n.contains("islamic") || n.contains("hijri")) {
        Some("hijri-new-year")
    } else if n.contains("mawlid") || n.contains("prophet") {
        Some("mawlid")
    } else {
        None
    }
}

fn kind_order(k: HolidayKind) -> u8 {
    match k {
        HolidayKind::Public => 0,
        HolidayKind::Islamic => 1,
        HolidayKind::Christian => 2,
        HolidayKind::Market => 3,
    }
}

/// Holidays from every source as one list, soonest first:
///
/// - one country's holiday on consecutive days is one item (`days`);
/// - one holiday in several countries (same first day, length and name) is one item with every
///   country;
/// - a Christian day and a public holiday of the same occasion on the same date are one item, the
///   Christian name with the public holiday's countries;
/// - an Islamic day and a public holiday of the same occasion within a day of each other (or
///   inside its days) are one item: the country's date and length, the Islamic name, still
///   expected;
/// - market closures stay as they are.
pub fn merge(items: Vec<Holiday>) -> Vec<Holiday> {
    let (mut public, rest): (Vec<Holiday>, Vec<Holiday>) = items
        .into_iter()
        .partition(|h| h.kind == HolidayKind::Public);
    // Runs of one country's holiday.
    public.sort_by(|a, b| {
        (a.countries.first(), &a.name, &a.date).cmp(&(b.countries.first(), &b.name, &b.date))
    });
    let mut runs: Vec<Holiday> = Vec::new();
    for h in public {
        if let Some(last) = runs.last_mut() {
            let next = day_number(&last.date).map(|d| d + last.days as i64);
            if last.name == h.name && last.countries == h.countries && next == day_number(&h.date) {
                last.days += h.days.max(1);
                continue;
            }
        }
        runs.push(h);
    }
    // One holiday, several countries.
    let mut shared: Vec<Holiday> = Vec::new();
    for h in runs {
        match shared
            .iter_mut()
            .find(|x| x.date == h.date && x.days == h.days && x.name == h.name)
        {
            Some(x) => {
                for c in h.countries {
                    if !x.countries.contains(&c) {
                        x.countries.push(c);
                    }
                }
            }
            None => shared.push(h),
        }
    }
    let mut out: Vec<Holiday> = Vec::new();
    for mut r in rest {
        if matches!(r.kind, HolidayKind::Islamic | HolidayKind::Christian) {
            if let Some(occ) = occasion(&r.name) {
                let (rd, rdate, rkind) = (day_number(&r.date), r.date.clone(), r.kind);
                let near = |p: &Holiday| {
                    let (Some(pd), Some(rd)) = (day_number(&p.date), rd) else {
                        return false;
                    };
                    occasion(&p.name) == Some(occ)
                        && match rkind {
                            HolidayKind::Christian => pd == rd,
                            _ => (pd - rd).abs() <= 1 || p.covers(&rdate),
                        }
                };
                let mut first = true;
                let mut i = 0;
                while i < shared.len() {
                    if near(&shared[i]) {
                        let p = shared.remove(i);
                        if first {
                            r.date = p.date.clone();
                            r.days = p.days;
                            first = false;
                        }
                        for c in p.countries {
                            if !r.countries.contains(&c) {
                                r.countries.push(c);
                            }
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
        out.push(r);
    }
    out.extend(shared);
    for h in &mut out {
        h.countries.sort();
        h.days = h.days.max(1);
    }
    out.sort_by(|a, b| {
        (&a.date, kind_order(a.kind), &a.name).cmp(&(&b.date, kind_order(b.kind), &b.name))
    });
    out
}
