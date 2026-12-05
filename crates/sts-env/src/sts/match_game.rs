//! Match and Keep's solver pick under [`StsConfig::match_game_solver`](super::StsConfig): an
//! exact expectimax over the public belief of the board (module docs "Match and Keep by rule").
//!
//! **Public information only.** The solver reads which positions are face down, the ids of the
//! cards the player has seen face up (`revealed`, the env's `event_memory`), the face-up card of
//! an attempt in progress, the matched ids, the attempts left and the ascension (which fixes the
//! constructor's six categories: a rare, an uncommon and a common card of the class's colour, a
//! colorless uncommon below A15 or a second curse at A15+, a curse, and the class's start card for
//! the event, each twice, J:events/shrines/GremlinMatchGame.java:52-89). A never-seen card's
//! identity is never read: the hidden cards are a uniform permutation of the categories not yet
//! pinned by a seen card (the constructor's shuffle, :46), the same belief the determinizer
//! re-rolls (`gremlin_match_game::redetermine_board`).
//!
//! **Value.** A matched pair obtains one copy of the card. Each category has a value by its kind
//! ([`kind_value`]): +1 for a rare, uncommon, common or colorless card, 0 for the start card
//! (Bash and its counterparts), -1 for a curse. The solver maximizes the expected sum over the
//! attempts left. Because the categories are exchangeable within a value class, the belief state
//! is the count of categories per (value class, status) with status HH (both copies unseen), RH
//! (one seen, one hidden) or RR (both seen), plus the attempts left: a few hundred states.
//!
//! **Ties** go to the move that keeps information flowing: at a first flip a hidden card before a
//! seen one; at a second flip a known match, then a hidden card, then a seen non-match. A known
//! curse pair is never completed while any other legal card exists (its value is below a miss).
//!
//! **Approximation.** At A15+ the two curse categories can draw the same curse (four copies of
//! one id, any two of which match); the belief treats them as two distinct pairs. Omamori (which
//! negates the next curses obtained) is not read: a curse is always -1.

use std::collections::HashMap;

use sts_engine::events::EventData;
use sts_engine::events::shrines::gremlin_match_game::Kind;
use sts_engine::game::Game;
use sts_engine::generated::ids::CardId;

const HH: usize = 0;
const RH: usize = 1;
const RR: usize = 2;
const CLASSES: usize = 3;
const TIE: f64 = 1e-9;

/// The value class of a kind: 0 a card worth adding, 1 the start card, 2 a curse.
fn class_of(kind: Kind) -> usize {
    match kind {
        Kind::Curse => 2,
        Kind::Bash => 1,
        Kind::Rare | Kind::Uncommon | Kind::Common | Kind::Colorless => 0,
    }
}

/// The value of obtaining a card of `kind` (module docs "Value").
pub fn kind_value(kind: Kind) -> f64 {
    match kind {
        Kind::Curse => -1.0,
        Kind::Bash => 0.0,
        Kind::Rare | Kind::Uncommon | Kind::Common | Kind::Colorless => 1.0,
    }
}

const CLASS_KIND: [Kind; CLASSES] = [Kind::Rare, Kind::Bash, Kind::Curse];

fn class_value(class: usize) -> f64 {
    kind_value(CLASS_KIND[class])
}

/// Categories per (value class, status), index `class * 3 + status`.
type Counts = [u8; CLASSES * 3];

const fn at(class: usize, status: usize) -> usize {
    class * 3 + status
}

fn hidden(s: &Counts) -> u32 {
    (0..CLASSES)
        .map(|c| 2 * s[at(c, HH)] as u32 + s[at(c, RH)] as u32)
        .sum()
}

fn seen(s: &Counts) -> u32 {
    (0..CLASSES)
        .map(|c| s[at(c, RH)] as u32 + 2 * s[at(c, RR)] as u32)
        .sum()
}

/// A first flip: a hidden card, or a seen card of a category of (class, status).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum First {
    Hidden,
    Seen(usize, usize),
}

/// A second flip, with the first card face up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Second {
    Match,
    Hidden,
    Waste,
}

#[derive(Default)]
struct Solver {
    memo: HashMap<(Counts, u8), f64>,
}

fn argmax<T: Copy>(options: &[(T, f64)]) -> Option<(T, f64)> {
    let mut best: Option<(T, f64)> = None;
    for &(m, v) in options {
        if best.is_none_or(|(_, b)| v > b + TIE) {
            best = Some((m, v));
        }
    }
    best
}

impl Solver {
    /// The expected value of the board `s` at an attempt's start with `a` attempts left.
    fn value(&mut self, s: Counts, a: u8) -> f64 {
        if a == 0 {
            return 0.0;
        }
        if let Some(&v) = self.memo.get(&(s, a)) {
            return v;
        }
        let options = self.first_options(&s, a);
        let v = argmax(&options).map_or(0.0, |(_, v)| v);
        self.memo.insert((s, a), v);
        v
    }

    fn first_options(&mut self, s: &Counts, a: u8) -> Vec<(First, f64)> {
        let mut out = Vec::new();
        let h = hidden(s);
        if h > 0 {
            let mut ev = 0.0;
            for c in 0..CLASSES {
                let hh = s[at(c, HH)];
                if hh > 0 {
                    let mut t = *s;
                    t[at(c, HH)] -= 1;
                    t[at(c, RH)] += 1;
                    ev += 2.0 * hh as f64 / h as f64 * self.after_first(&t, c, RH, a);
                }
                let rh = s[at(c, RH)];
                if rh > 0 {
                    let mut t = *s;
                    t[at(c, RH)] -= 1;
                    t[at(c, RR)] += 1;
                    ev += rh as f64 / h as f64 * self.after_first(&t, c, RR, a);
                }
            }
            out.push((First::Hidden, ev));
        }
        for c in 0..CLASSES {
            for st in [RH, RR] {
                if s[at(c, st)] > 0 {
                    out.push((First::Seen(c, st), self.after_first(s, c, st, a)));
                }
            }
        }
        out
    }

    /// The value once a card of a category of (`c`, `st`) in `s` is face up.
    fn after_first(&mut self, s: &Counts, c: usize, st: usize, a: u8) -> f64 {
        let options = self.second_options(s, c, st, a);
        argmax(&options).map_or(0.0, |(_, v)| v)
    }

    fn second_options(&mut self, s: &Counts, c: usize, st: usize, a: u8) -> Vec<(Second, f64)> {
        let mut out = Vec::new();
        if st == RR {
            let mut t = *s;
            t[at(c, RR)] -= 1;
            out.push((Second::Match, class_value(c) + self.value(t, a - 1)));
        }
        let h = hidden(s);
        if h > 0 {
            let mut ev = 0.0;
            if st == RH {
                let mut t = *s;
                t[at(c, RH)] -= 1;
                ev += (class_value(c) + self.value(t, a - 1)) / h as f64;
            }
            for d in 0..CLASSES {
                let hh = s[at(d, HH)];
                if hh > 0 {
                    let mut t = *s;
                    t[at(d, HH)] -= 1;
                    t[at(d, RH)] += 1;
                    ev += 2.0 * hh as f64 / h as f64 * self.value(t, a - 1);
                }
                let rh = s[at(d, RH)] - u8::from(st == RH && d == c);
                if rh > 0 {
                    let mut t = *s;
                    t[at(d, RH)] -= 1;
                    t[at(d, RR)] += 1;
                    ev += rh as f64 / h as f64 * self.value(t, a - 1);
                }
            }
            out.push((Second::Hidden, ev));
        }
        let others = seen(s) - 1 - u32::from(st == RR);
        if others > 0 {
            out.push((Second::Waste, self.value(*s, a - 1)));
        }
        out
    }
}

/// The public view of a Match and Keep board at a MATCH_GAME decision.
pub struct Board<'a> {
    pub ascension: i32,
    /// Per position, the card's id once the player has seen it face up, else `None`.
    pub seen: &'a [Option<CardId>],
    /// Per position, whether the card is face down (the legal picks).
    pub face_down: &'a [bool],
    /// The position of the face-up first card of an attempt in progress.
    pub face_up: Option<usize>,
    /// The ids of the pairs matched so far.
    pub matched: &'a [CardId],
    /// Attempts left, the current one included.
    pub attempts: u8,
}

impl Board<'_> {
    fn copies_seen(&self, id: CardId) -> usize {
        self.seen.iter().filter(|&&s| s == Some(id)).count()
    }

    fn class_status(&self, id: CardId) -> (usize, usize) {
        let st = if self.copies_seen(id) >= 2 { RR } else { RH };
        (class_of(Kind::of(id)), st)
    }

    fn counts(&self) -> Counts {
        let mut remaining = [0u32; 6];
        for k in Kind::ORDER {
            remaining[k as usize] = k.categories(self.ascension);
        }
        for &id in self.matched {
            let k = Kind::of(id) as usize;
            remaining[k] = remaining[k].saturating_sub(1);
        }
        let mut s: Counts = [0; CLASSES * 3];
        let mut ids: Vec<CardId> = self.seen.iter().flatten().copied().collect();
        ids.sort_by_key(|id| id.index());
        ids.dedup();
        for id in ids {
            let n = self.copies_seen(id);
            let (k, c) = (Kind::of(id), class_of(Kind::of(id)));
            s[at(c, RR)] += (n / 2) as u8;
            s[at(c, RH)] += (n % 2) as u8;
            remaining[k as usize] = remaining[k as usize].saturating_sub(n.div_ceil(2) as u32);
        }
        for k in Kind::ORDER {
            s[at(class_of(k), HH)] += remaining[k as usize] as u8;
        }
        s
    }

    fn lowest(&self, pred: impl Fn(usize) -> bool) -> Option<usize> {
        (0..self.face_down.len()).find(|&i| self.face_down[i] && pred(i))
    }

    /// The solver's pick: the board position to flip; `None` when no card is face down.
    pub fn pick(&self) -> Option<usize> {
        let s = self.counts();
        let mut solver = Solver::default();
        let hidden_pos = self.lowest(|i| self.seen[i].is_none());
        let a = self.attempts.max(1);
        let chosen = match self.face_up.and_then(|p| self.seen.get(p).copied().flatten()) {
            Some(up) => {
                let (c, st) = self.class_status(up);
                let options = solver.second_options(&s, c, st, a);
                match argmax(&options).map(|(m, _)| m) {
                    Some(Second::Match) => self.lowest(|i| self.seen[i] == Some(up)),
                    Some(Second::Hidden) => hidden_pos,
                    Some(Second::Waste) => {
                        self.lowest(|i| self.seen[i].is_some_and(|id| id != up))
                    }
                    None => None,
                }
            }
            None => {
                let options = solver.first_options(&s, a);
                match argmax(&options).map(|(m, _)| m) {
                    Some(First::Hidden) => hidden_pos,
                    Some(First::Seen(c, st)) => self.lowest(|i| {
                        self.seen[i].is_some_and(|id| self.class_status(id) == (c, st))
                    }),
                    None => None,
                }
            }
        };
        chosen.or_else(|| self.lowest(|_| true))
    }
}

/// The solver's pick for the game's Match and Keep board (`None` off the event).
pub fn solver_pick(g: &Game) -> Option<usize> {
    let Some(EventData::MatchAndKeep(f)) = g.room.event.as_deref().map(|e| &e.data) else {
        return None;
    };
    let seen: Vec<Option<CardId>> = f
        .cards
        .iter()
        .zip(&f.revealed)
        .map(|(&c, &r)| r.then(|| g.cards[c].id))
        .collect();
    let matched: Vec<CardId> = f
        .matched_cards
        .iter()
        .filter_map(|j| CardId::ALL.iter().find(|c| c.java_id() == *j).copied())
        .collect();
    let face_up = if f.card_flipped {
        f.chosen_card
            .and_then(|c| f.cards.iter().position(|&x| x == c))
    } else {
        None
    };
    Board {
        ascension: g.ascension_level,
        seen: &seen,
        face_down: &f.flipped,
        face_up,
        matched: &matched,
        attempts: f.attempt_count.clamp(0, u8::MAX as i32) as u8,
    }
    .pick()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE: CardId = CardId::Offering;
    const CURSE: CardId = CardId::Doubt;
    const BASH: CardId = CardId::Bash;

    fn board<'a>(
        seen: &'a [Option<CardId>],
        face_down: &'a [bool],
        face_up: Option<usize>,
        attempts: u8,
    ) -> Board<'a> {
        Board { ascension: 20, seen, face_down, face_up, matched: &[], attempts }
    }

    #[test]
    fn fresh_board_flips_a_hidden_card() {
        let seen = [None; 12];
        let down = [true; 12];
        assert_eq!(board(&seen, &down, None, 5).pick(), Some(0));
    }

    #[test]
    fn known_good_pair_is_matched() {
        let mut seen = [None; 12];
        seen[3] = Some(RARE);
        seen[7] = Some(RARE);
        let down = [true; 12];
        // The last attempt: the sure +1 beats any gamble.
        assert_eq!(board(&seen, &down, None, 1).pick(), Some(3));
        let mut down2 = down;
        down2[3] = false;
        assert_eq!(board(&seen, &down2, Some(3), 1).pick(), Some(7));
    }

    #[test]
    fn known_curse_pair_is_never_completed() {
        let mut seen = [None; 12];
        seen[0] = Some(CURSE);
        seen[1] = Some(CURSE);
        let mut down = [true; 12];
        down[0] = false;
        for a in 1..=5 {
            let p = board(&seen, &down, Some(0), a).pick();
            assert_ne!(p, Some(1), "attempts {a}");
        }
    }

    #[test]
    fn a_seen_curse_first_wastes_on_a_seen_card_not_a_hidden_one_at_the_end() {
        // With one attempt left and a curse face up, a hidden flip risks its partner (-1/h);
        // flipping a seen non-matching card is a sure 0.
        let mut seen = [None; 12];
        seen[0] = Some(CURSE);
        seen[5] = Some(BASH);
        let mut down = [true; 12];
        down[0] = false;
        assert_eq!(board(&seen, &down, Some(0), 1).pick(), Some(5));
    }

    #[test]
    fn the_pick_is_always_face_down() {
        let mut seen = [None; 10];
        seen[2] = Some(RARE);
        seen[4] = Some(CURSE);
        seen[9] = Some(BASH);
        let mut down = [true; 10];
        down[2] = false;
        for a in 1..=5 {
            for face_up in [None, Some(2)] {
                let mut d = down;
                if face_up.is_none() {
                    d[2] = true;
                }
                let p = board(&seen, &d, face_up, a).pick().expect("a face-down card");
                assert!(d[p], "attempts {a}, face_up {face_up:?}: {p}");
            }
        }
    }

    #[test]
    fn fresh_board_value_beats_the_lowest_position_rule() {
        // A20's fresh board: three good categories, the start card, two curses.
        let mut s: Counts = [0; 9];
        s[at(0, HH)] = 3;
        s[at(1, HH)] = 1;
        s[at(2, HH)] = 2;
        let v = Solver::default().value(s, 5);
        assert!(v > 0.5, "{v}");
    }
}
