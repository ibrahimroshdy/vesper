//! The order photos come round in (decision D46): one shuffled deck for the whole hub. Every
//! visit to a photo page takes the next card; no photo comes round twice until every photo has
//! been shown, then the deck is shuffled again with whatever the sources hold by then (new
//! photos join there). A visit is a layout and a rotation slot: two screens showing the same
//! layout ask for the same slot at the same moment and get the same photo, so a room with two
//! screens never shows two different photos for the same page.

use std::collections::VecDeque;

/// How many visits keep the card they were dealt (a screen asking again, its prefetch, its
/// mirror in the panel).
const REMEMBER: usize = 512;

/// A visit: the layout's fingerprint and the rotation slot.
pub type Visit = (u64, i64);

pub struct Deck {
    order: Vec<String>,
    pos: usize,
    /// Shuffles so far.
    pub cycle: u64,
    rng: u64,
    dealt: VecDeque<(Visit, String)>,
}

impl Deck {
    pub fn new(seed: u64) -> Deck {
        Deck {
            order: Vec::new(),
            pos: 0,
            cycle: 0,
            rng: seed,
            dealt: VecDeque::new(),
        }
    }

    /// splitmix64.
    fn next(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle(&mut self, all: &[String]) {
        let mut order = all.to_vec();
        order.sort();
        order.dedup();
        for i in (1..order.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        // The photo just shown does not open the next round: the same photo twice in a row
        // reads as the screen being stuck.
        if order.len() >= 2 && self.dealt.back().is_some_and(|(_, k)| *k == order[0]) {
            order.swap(0, 1);
        }
        self.order = order;
        self.pos = 0;
        self.cycle += 1;
    }

    /// The photo for `visit`: the one it was dealt, if that one is still `ok`; else the next card
    /// that is (a card no longer in the sources, or refused, is passed over). `all` is every photo
    /// the sources hold now; it is read only when the deck runs out.
    pub fn deal(
        &mut self,
        visit: Visit,
        all: &[String],
        ok: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        if let Some((_, k)) = self.dealt.iter().find(|(v, _)| *v == visit) {
            if ok(k) {
                return Some(k.clone());
            }
            self.forget(visit);
        }
        // At most the rest of this deck and one fresh shuffle.
        let mut shuffled = false;
        loop {
            if self.pos >= self.order.len() {
                if shuffled || all.is_empty() {
                    return None;
                }
                self.shuffle(all);
                shuffled = true;
                continue;
            }
            let k = self.order[self.pos].clone();
            self.pos += 1;
            if ok(&k) {
                self.dealt.push_back((visit, k.clone()));
                while self.dealt.len() > REMEMBER {
                    self.dealt.pop_front();
                }
                return Some(k);
            }
        }
    }

    /// The card `visit` was dealt, if it was and that one is still `ok`: dealing nothing (the
    /// panel's previews look a visit's photo up this way, D46).
    pub fn dealt(&self, visit: Visit, ok: &dyn Fn(&str) -> bool) -> Option<String> {
        self.dealt
            .iter()
            .find(|(v, k)| *v == visit && ok(k))
            .map(|(_, k)| k.clone())
    }

    /// Drop the card `visit` was dealt (it could not be shown): the next `deal` takes a new one.
    pub fn forget(&mut self, visit: Visit) {
        self.dealt.retain(|(v, _)| *v != visit);
    }

    /// The last card dealt, else the next of the deck (shuffled now if it never was): what a
    /// held page or a preview shows, dealing nothing.
    pub fn peek(&mut self, all: &[String], ok: &dyn Fn(&str) -> bool) -> Option<String> {
        if self.order.is_empty() && !all.is_empty() {
            self.shuffle(all);
        }
        self.dealt
            .iter()
            .rev()
            .map(|(_, k)| k)
            .chain(self.order.iter().skip(self.pos))
            .find(|k| ok(k))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn keys(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("folder:p{i:03}.jpg")).collect()
    }

    #[test]
    fn a_new_round_never_starts_with_the_photo_just_shown() {
        for n in [2, 3, 7] {
            let all = keys(n);
            for seed in 0..40 {
                let mut d = Deck::new(seed);
                let mut last: Option<String> = None;
                for i in 0..(n as i64 * 12) {
                    let k = d.deal((1, i), &all, &|_| true).unwrap();
                    assert_ne!(
                        Some(&k),
                        last.as_ref(),
                        "{n} photos, seed {seed}, visit {i}"
                    );
                    last = Some(k);
                }
            }
        }
    }

    #[test]
    fn every_photo_comes_round_once_before_any_comes_round_again() {
        let all = keys(25);
        let mut d = Deck::new(7);
        let ok = |_: &str| true;
        let mut cycles: Vec<Vec<String>> = Vec::new();
        for c in 0..3 {
            let seen: Vec<String> = (0..25)
                .map(|i| d.deal((1, c * 25 + i), &all, &ok).unwrap())
                .collect();
            let set: HashSet<&String> = seen.iter().collect();
            assert_eq!(set.len(), 25, "cycle {c} shows every photo once");
            cycles.push(seen);
        }
        assert_ne!(cycles[0], cycles[1], "shuffled again each cycle");
        assert_ne!(cycles[0], all, "and shuffled at all");
    }

    #[test]
    fn the_same_visit_gets_the_same_photo_and_the_next_visit_the_next() {
        let all = keys(10);
        let mut d = Deck::new(3);
        let ok = |_: &str| true;
        let a = d.deal((9, 100), &all, &ok).unwrap();
        // The other screen on the same layout, and the panel's mirror, ask for the same slot.
        assert_eq!(d.deal((9, 100), &all, &ok).unwrap(), a);
        let b = d.deal((9, 101), &all, &ok).unwrap();
        assert_ne!(a, b);
        // A screen on another layout takes the next card from the same deck.
        let c = d.deal((4, 7), &all, &ok).unwrap();
        assert!(c != a && c != b);
        assert_eq!(d.peek(&all, &ok).unwrap(), c);
        // A deck nothing was dealt from yet shows the card it would deal first.
        let mut fresh = Deck::new(5);
        let first = fresh.peek(&all, &ok).unwrap();
        assert_eq!(fresh.deal((1, 1), &all, &ok).unwrap(), first);
        // Looked up, a visit's card is found; one never dealt is not, and nothing is dealt.
        assert_eq!(d.dealt((9, 101), &ok), Some(b));
        assert_eq!(d.dealt((9, 102), &ok), None);
        assert_eq!(d.peek(&all, &ok).unwrap(), c);
    }

    #[test]
    fn two_hubs_with_the_same_seed_deal_the_same_order() {
        let all = keys(12);
        let ok = |_: &str| true;
        let (mut x, mut y) = (Deck::new(42), Deck::new(42));
        for v in 0..30 {
            assert_eq!(x.deal((1, v), &all, &ok), y.deal((2, v), &all, &ok));
        }
    }

    #[test]
    fn new_photos_join_at_the_next_shuffle_and_gone_ones_are_passed_over() {
        let mut all = keys(5);
        let mut d = Deck::new(11);
        let ok = |_: &str| true;
        let first: Vec<String> = (0..3).map(|v| d.deal((1, v), &all, &ok).unwrap()).collect();
        all.push("folder:new.jpg".into());
        let rest: Vec<String> = (3..5).map(|v| d.deal((1, v), &all, &ok).unwrap()).collect();
        assert!(!first.iter().chain(&rest).any(|k| k == "folder:new.jpg"));
        let next: Vec<String> = (5..11)
            .map(|v| d.deal((1, v), &all, &ok).unwrap())
            .collect();
        assert!(
            next.iter().any(|k| k == "folder:new.jpg"),
            "joined the next cycle"
        );
        // A photo the sources no longer hold is skipped.
        let gone = next[0].clone();
        let without = |k: &str| k != gone;
        for v in 11..17 {
            assert_ne!(d.deal((1, v), &all, &without).unwrap(), gone);
        }
        // Nothing to show: nothing dealt.
        assert_eq!(Deck::new(1).deal((1, 1), &[], &ok), None);
        assert_eq!(d.deal((1, 99), &all, &|_: &str| false), None);
    }
}
