//! What reading a CalDAV server's XML may cost (decision D50): whatever an answer of the size
//! the hub accepts holds, reading it stays far under the 192 MiB the hub's container has, and a
//! real answer of that size still reads. A test program of its own: it counts every byte the
//! process asks for.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use vesper_server::caldav::{merge, multistatus};
use vesper_server::widgets::calendar::MAX_FEED_BYTES;

struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn took(n: usize) {
    let now = NOW.fetch_add(n, Ordering::Relaxed) + n;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

// SAFETY: every call goes to the system allocator unchanged; only sizes are counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        took(l.size());
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        // A grown block may be a copy beside the old one: both count while it is made.
        took(n);
        let q = System.realloc(p, l, n);
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// The most memory `f` had at once beyond what there was before, in MB, and what it gave.
fn peak<T>(f: impl FnOnce() -> T) -> (f64, T) {
    let before = NOW.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let r = f();
    let most = PEAK.load(Ordering::Relaxed) - before;
    (most as f64 / 1e6, r)
}

const HEAD: &str = r#"<D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">"#;
const TAIL: &str = "</D:multistatus>";

/// `first`, then `unit` (given its number) repeated until the document is `size` bytes, then
/// `last`.
fn filled(size: usize, first: &str, unit: impl Fn(usize) -> String, last: &str) -> String {
    let mut s = format!("{HEAD}{first}");
    let end = last.len() + TAIL.len();
    let mut i = 0;
    loop {
        let u = unit(i);
        if s.len() + u.len() + end > size {
            break;
        }
        s.push_str(&u);
        i += 1;
    }
    s.push_str(last);
    s.push_str(TAIL);
    s
}

/// Elements one inside the other until the document is `size` bytes.
fn nested(size: usize, open: impl Fn(usize) -> String) -> String {
    let mut s = String::from(HEAD);
    let mut n = 0;
    loop {
        let o = open(n);
        if s.len() + o.len() + (n + 1) * "</a>".len() + TAIL.len() > size {
            break;
        }
        s.push_str(&o);
        n += 1;
    }
    s.push_str(&"</a>".repeat(n));
    s.push_str(TAIL);
    s
}

/// `n` attributes, each with its own name.
fn attributes(n: usize) -> String {
    let each: Vec<String> = (0..n).map(|i| format!(" a{i}=''")).collect();
    each.concat()
}

/// A REPORT's answer as a server writes one, indented, every event of the fewest lines there are.
fn report(size: usize) -> String {
    filled(
        size,
        "",
        |i| {
            format!(
                "\n  <D:response>\n    <D:href>/user/family/{i:08}.ics</D:href>\n    <D:propstat>\n      <D:prop>\n        <D:getetag>\"{i:08}\"</D:getetag>\n        <C:calendar-data>BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{i:08}\r\nSUMMARY:Event {i}\r\nDTSTART:20261022T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n</C:calendar-data>\n      </D:prop>\n      <D:status>HTTP/1.1 200 OK</D:status>\n    </D:propstat>\n  </D:response>"
            )
        },
        "",
    )
}

#[test]
fn no_answer_costs_much_memory_and_a_real_one_of_the_largest_size_reads() {
    let full = MAX_FEED_BYTES;
    // The largest answer read, from a server that packs events as tightly as it can.
    let xml = report(full);
    let (mb, list) = peak(|| multistatus(&xml));
    let list = list.expect("a real answer reads");
    let events = list.len();
    println!("a {} byte REPORT, {events} events: {mb:.1} MB", xml.len());
    assert!(events > 9_000, "{events}");
    assert!(mb < 60.0, "{mb:.1} MB");
    let parts: Vec<&str> = list
        .iter()
        .filter_map(|r| r.props.calendar_data.as_deref())
        .collect();
    assert_eq!(merge(&parts).matches("BEGIN:VEVENT").count(), events);
    drop(list);

    // Answers made to cost: read or refused, they stay small.
    let each = |unit: &'static str| filled(full, "", move |_| unit.to_owned(), "");
    let scope: Vec<String> = (0..28).map(|i| format!(" xmlns:n{i}='u'")).collect();
    let scope = scope.concat();
    let namespace = |i: usize| format!("<a xmlns:n{i}=\"u{i}\">");
    let cases: Vec<(&str, String)> = vec![
        ("a namespace a level, 258 KB", nested(258_000, namespace)),
        ("a namespace a level, 1.1 MB", nested(1_100_000, namespace)),
        (
            "31 namespaces in scope of every element",
            filled(
                full,
                &format!("<a{scope}>"),
                |_| "<b xmlns:o='u'/>".to_owned(),
                "</a>",
            ),
        ),
        ("namespaces all different", {
            filled(full, "", |i| format!("<b xmlns:n{i}='u{i}'/>"), "")
        }),
        ("empty elements", each("<a/>")),
        ("elements and text by turns", each("<a/>b")),
        (
            "elements nested to the end",
            nested(full, |_| "<a>".to_owned()),
        ),
        (
            "elements of 60 attributes",
            filled(full, "", |_| format!("<a{}/>", attributes(60)), ""),
        ),
        (
            "one element of 60,000 attributes",
            filled(
                full,
                &format!("<a{}/>", attributes(60_000)),
                |_| " ".to_owned(),
                "",
            ),
        ),
        (
            "responses of an href only",
            each("<D:response><D:href>a</D:href></D:response>"),
        ),
        ("empty responses", each("<D:response/>")),
        (
            "one text of character references",
            filled(
                full,
                "<D:response><D:href>",
                |_| "&#97;".to_owned(),
                "</D:href></D:response>",
            ),
        ),
        ("comments", each("<!---->")),
        ("equals signs", each("=")),
    ];
    let mut worst = (0.0, "");
    for (name, xml) in &cases {
        assert!(xml.len() <= full, "{name}");
        let (mb, r) = peak(|| multistatus(xml));
        println!(
            "{name}: {} bytes, {mb:.1} MB, {}",
            xml.len(),
            if r.is_ok() { "read" } else { "refused" }
        );
        if mb > worst.0 {
            worst = (mb, name);
        }
    }
    println!("worst of these: {:.1} MB, {}", worst.0, worst.1);
    assert!(worst.0 < 60.0, "{}: {:.1} MB", worst.1, worst.0);

    // Just inside every limit at once, filled up to the size limit with what makes the parser
    // set the most aside: the most an answer that is read can cost. (48 MB of it is room for
    // attributes the parser asks for and never touches: of 111 MB asked for, 45 MB was used,
    // by the process's resident size on macOS, 2026-12-15.)
    let response = "<D:response><D:href>a</D:href><D:propstat/></D:response>";
    let inside = |unit: &str, n: usize| {
        filled(
            full,
            &format!(
                "{}<a{scope}>{}</a>{}",
                response.repeat(19_999),
                unit.repeat(n),
                "<a/>b".repeat(99_000)
            ),
            |_| "=".to_owned(),
            "",
        )
    };
    for (name, xml) in [
        ("namespaces", inside("<b xmlns:o='u'/>", 99_900)),
        ("attributes", inside("<b o='u'/>", 99_900)),
    ] {
        let (mb, r) = peak(|| multistatus(&xml));
        println!(
            "the most that is read, {name}: {} bytes, {mb:.1} MB",
            xml.len()
        );
        assert_eq!(r.map(|l| l.len()), Ok(19_999), "{name}");
        assert!(mb < 120.0, "{name}: {mb:.1} MB");
    }

    // And what follows for a calendar's own text: put together, then read as any feed is.
    let home = chrono_tz::Tz::UTC;
    let event = "BEGIN:VEVENT\nUID:a\nDTSTART:20261022\nEND:VEVENT\n";
    for (name, unit) in [("events", event), ("lines", "A\n"), ("folds", "\n a")] {
        let ics = format!(
            "BEGIN:VCALENDAR\nX:\n{}",
            unit.repeat((full - 20) / unit.len())
        );
        let (a, merged) = peak(|| merge(&[&ics]));
        let (b, r) = peak(|| vesper_server::ics::read(&merged, home));
        let (c, _) = peak(|| vesper_server::ics::read(&ics, home));
        println!(
            "5 MB of {name}: put together {a:.1} MB, read {b:.1} MB ({}), a link's {c:.1} MB",
            r.map_or(0, |c| c.events.len())
        );
        assert!(a < 60.0, "{name}: {a:.1} MB");
    }
}
