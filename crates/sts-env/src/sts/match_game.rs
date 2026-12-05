//! Match and Keep's solver pick under [`StsConfig::match_game_solver`](super::StsConfig): an
//! exact expectimax over the public belief of the board (module docs "Match and Keep by rule"),
//! valued by the caller's win-probability table ([`MatchValues`]).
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
//! **Value.** A matched pair obtains one copy of the card, and a kept set is worth the sum of its
//! cards' values. A card's value is the table's: the win-probability delta of obtaining that card
//! (through the obtain path, so eggs and relics such as Omamori act), measured once per event by
//! the caller over every card the board's categories can hold ([`pools`]). A seen card is worth
//! its own entry. A hidden category is worth its blind pool prior, the mean entry over its kind's
//! pool; a hidden curse category is worth a seen curse's own entry while one is on the board
//! (the relics that price curses price them all), else the curse prior. A card the table does not
//! price panics: the solver never values a card by a rule of its own.
//!
//! **Ties** go to the move that keeps information flowing: at a first flip a hidden card before a
//! seen one; at a second flip a hidden card, then a seen non-match, then a known match (so a pair
//! is completed only when that is strictly better, and a known wanted pair may be deferred to a
//! later attempt).
//!
//! **Approximation.** A hidden category is valued at its prior, not branched over its pool's
//! cards: the pick re-solves at every flip with the seen cards' own values. At A15+ the two curse
//! categories can draw the same curse (four copies of one id, any two of which match); the belief
//! treats them as two distinct pairs.

use std::collections::HashMap;

use sts_engine::events::EventData;
pub use sts_engine::events::shrines::gremlin_match_game::Kind;
use sts_engine::game::Game;
use sts_engine::generated::ids::CardId;

const HH: u8 = 0;
const RH: u8 = 1;
const RR: u8 = 2;
const GONE: u8 = 3;
const CATS: usize = 6;
const TIE: f64 = 1e-9;

/// The caller's per-card values for one Match and Keep event (module docs "Value"): valid on
/// the floor it was set for only.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchValues {
    pub floor: i32,
    pub cards: HashMap<CardId, f64>,
}

impl MatchValues {
    fn of(&self, id: CardId) -> f64 {
        *self.cards.get(&id).unwrap_or_else(|| {
            panic!(
                "match_game_solver: the value table has no entry for {} (it must price every \
                 card of match_game_pools())",
                id.java_id()
            )
        })
    }

    /// The blind prior of a hidden category of `kind`: the mean value over its pool.
    fn prior(&self, pool: &[CardId], kind: Kind) -> f64 {
        assert!(
            !pool.is_empty(),
            "match_game_solver: the {kind:?} pool is empty"
        );
        pool.iter().map(|&id| self.of(id)).sum::<f64>() / pool.len() as f64
    }
}

/// The cards each kind's category can hold on `g`'s board ([`Kind::pool`]): what the caller
/// prices.
pub fn pools(g: &Game) -> Vec<(Kind, Vec<CardId>)> {
    Kind::ORDER
        .into_iter()
        .filter(|k| k.categories(g.ascension_level) > 0)
        .map(|k| (k, k.pool(g)))
        .collect()
}

/// Per category, its status: HH (both copies unseen), RH (one seen), RR (both seen) or GONE.
type State = [u8; CATS];

fn hidden(s: &State) -> u32 {
    s.iter()
        .map(|&st| match st {
            HH => 2,
            RH => 1,
            _ => 0,
        })
        .sum()
}

fn seen(s: &State) -> u32 {
    s.iter()
        .map(|&st| match st {
            RH => 1,
            RR => 2,
            _ => 0,
        })
        .sum()
}

fn with(s: &State, c: usize, st: u8) -> State {
    let mut t = *s;
    t[c] = st;
    t
}

/// A first flip: a hidden card, or a seen card of category `c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum First {
    Hidden,
    Seen(usize),
}

/// A second flip, with the first card face up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Second {
    Hidden,
    Waste,
    Match,
}

struct Solver {
    values: [f64; CATS],
    memo: HashMap<(State, u8), f64>,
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
    fn new(values: [f64; CATS]) -> Self {
        Self {
            values,
            memo: HashMap::new(),
        }
    }

    /// The expected value of the board `s` at an attempt's start with `a` attempts left.
    fn value(&mut self, s: State, a: u8) -> f64 {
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

    fn first_options(&mut self, s: &State, a: u8) -> Vec<(First, f64)> {
        let mut out = Vec::new();
        let h = hidden(s);
        if h > 0 {
            let mut ev = 0.0;
            for c in 0..CATS {
                match s[c] {
                    HH => ev += 2.0 / h as f64 * self.after_first(&with(s, c, RH), c, RH, a),
                    RH => ev += 1.0 / h as f64 * self.after_first(&with(s, c, RR), c, RR, a),
                    _ => {}
                }
            }
            out.push((First::Hidden, ev));
        }
        for c in 0..CATS {
            if s[c] == RH || s[c] == RR {
                out.push((First::Seen(c), self.after_first(s, c, s[c], a)));
            }
        }
        out
    }

    /// The value once a card of category `c` (status `st` in `s`) is face up.
    fn after_first(&mut self, s: &State, c: usize, st: u8, a: u8) -> f64 {
        let options = self.second_options(s, c, st, a);
        argmax(&options).map_or(0.0, |(_, v)| v)
    }

    fn second_options(&mut self, s: &State, c: usize, st: u8, a: u8) -> Vec<(Second, f64)> {
        let mut out = Vec::new();
        let h = hidden(s);
        if h > 0 {
            let mut ev = 0.0;
            if st == RH {
                ev += (self.values[c] + self.value(with(s, c, GONE), a - 1)) / h as f64;
            }
            for d in 0..CATS {
                match s[d] {
                    HH => ev += 2.0 / h as f64 * self.value(with(s, d, RH), a - 1),
                    RH if !(st == RH && d == c) => {
                        ev += 1.0 / h as f64 * self.value(with(s, d, RR), a - 1)
                    }
                    _ => {}
                }
            }
            out.push((Second::Hidden, ev));
        }
        if seen(s) > 1 + u32::from(st == RR) {
            out.push((Second::Waste, self.value(*s, a - 1)));
        }
        if st == RR {
            out.push((
                Second::Match,
                self.values[c] + self.value(with(s, c, GONE), a - 1),
            ));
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
    /// The card values ([`MatchValues`]) and each kind's blind prior ([`MatchValues::prior`]).
    pub values: &'a MatchValues,
    pub priors: &'a [(Kind, f64)],
}

/// A category on the board: the seen card that pins it, if any, and its status.
#[derive(Clone, Copy, Debug)]
struct Cat {
    kind: Kind,
    id: Option<CardId>,
    status: u8,
}

impl Board<'_> {
    fn copies_seen(&self, id: CardId) -> usize {
        self.seen.iter().filter(|&&s| s == Some(id)).count()
    }

    fn categories(&self) -> Vec<Cat> {
        let mut remaining = [0u32; 6];
        for k in Kind::ORDER {
            remaining[k as usize] = k.categories(self.ascension);
        }
        for &id in self.matched {
            let k = Kind::of(id) as usize;
            remaining[k] = remaining[k].saturating_sub(1);
        }
        let mut ids: Vec<CardId> = self.seen.iter().flatten().copied().collect();
        ids.sort_by_key(|id| id.index());
        ids.dedup();
        let mut cats = Vec::with_capacity(CATS);
        for id in ids {
            let (n, kind) = (self.copies_seen(id), Kind::of(id));
            for _ in 0..n / 2 {
                cats.push(Cat {
                    kind,
                    id: Some(id),
                    status: RR,
                });
            }
            if n % 2 == 1 {
                cats.push(Cat {
                    kind,
                    id: Some(id),
                    status: RH,
                });
            }
            let k = kind as usize;
            remaining[k] = remaining[k].saturating_sub(n.div_ceil(2) as u32);
        }
        for kind in Kind::ORDER {
            for _ in 0..remaining[kind as usize] {
                cats.push(Cat {
                    kind,
                    id: None,
                    status: HH,
                });
            }
        }
        assert!(
            cats.len() <= CATS,
            "match_game_solver: {} categories on the board",
            cats.len()
        );
        cats
    }

    fn prior(&self, kind: Kind) -> f64 {
        self.priors
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|&(_, v)| v)
            .unwrap_or_else(|| panic!("match_game_solver: no prior for the {kind:?} pool"))
    }

    /// Module docs "Value": a seen card's own entry; a hidden curse a seen curse's entry, else
    /// the curse prior; any other hidden category its kind's prior.
    fn value_of(&self, cat: &Cat) -> f64 {
        match (cat.id, cat.kind) {
            (Some(id), _) => self.values.of(id),
            (None, Kind::Curse) => self
                .seen
                .iter()
                .flatten()
                .find(|id| Kind::of(**id) == Kind::Curse)
                .map_or_else(|| self.prior(Kind::Curse), |&id| self.values.of(id)),
            (None, kind) => self.prior(kind),
        }
    }

    fn lowest(&self, pred: impl Fn(usize) -> bool) -> Option<usize> {
        (0..self.face_down.len()).find(|&i| self.face_down[i] && pred(i))
    }

    /// The solver's pick: the board position to flip; `None` when no card is face down.
    pub fn pick(&self) -> Option<usize> {
        let cats = self.categories();
        let mut state: State = [GONE; CATS];
        let mut values = [0.0; CATS];
        for (i, c) in cats.iter().enumerate() {
            state[i] = c.status;
            values[i] = self.value_of(c);
        }
        let mut solver = Solver::new(values);
        let hidden_pos = self.lowest(|i| self.seen[i].is_none());
        let a = self.attempts.max(1);
        let up = self
            .face_up
            .and_then(|p| self.seen.get(p).copied().flatten());
        match up {
            Some(up) => {
                let c = (0..cats.len())
                    .filter(|&i| cats[i].id == Some(up))
                    .max_by_key(|&i| cats[i].status)
                    .expect("the face-up card's category");
                let options = solver.second_options(&state, c, cats[c].status, a);
                match argmax(&options).map(|(m, _)| m)? {
                    Second::Match => self.lowest(|i| self.seen[i] == Some(up)),
                    Second::Hidden => hidden_pos,
                    Second::Waste => self.lowest(|i| self.seen[i].is_some_and(|id| id != up)),
                }
            }
            None => {
                let options = solver.first_options(&state, a);
                match argmax(&options).map(|(m, _)| m)? {
                    First::Hidden => hidden_pos,
                    First::Seen(c) => self.lowest(|i| self.seen[i] == cats[c].id),
                }
            }
        }
    }
}

/// Whether the room's event is Match and Keep (public once the room is entered): where a value
/// table must be set before the board's first flip.
pub fn in_event(g: &Game) -> bool {
    matches!(
        g.room.event.as_deref().map(|e| &e.data),
        Some(EventData::MatchAndKeep(_))
    )
}

/// The solver's pick for the game's Match and Keep board (`None` off the event). Panics without
/// a value table set for this floor: the solver has no values of its own.
pub fn solver_pick(g: &Game, values: Option<&MatchValues>) -> Option<usize> {
    let Some(EventData::MatchAndKeep(f)) = g.room.event.as_deref().map(|e| &e.data) else {
        return None;
    };
    let values = values.unwrap_or_else(|| {
        panic!(
            "match_game_solver is on but no value table was set (EnvEpisode.set_match_values) \
             for the Match and Keep on floor {}",
            g.floor_num
        )
    });
    assert_eq!(
        values.floor, g.floor_num,
        "match_game_solver: the value table was set for floor {}, the board is on floor {}",
        values.floor, g.floor_num
    );
    let priors: Vec<(Kind, f64)> = pools(g)
        .into_iter()
        .map(|(k, pool)| (k, values.prior(&pool, k)))
        .collect();
    let seen: Vec<Option<CardId>> = f
        .cards
        .iter()
        .zip(&f.revealed)
        .map(|(&c, &r)| r.then(|| g.cards[c].id))
        .collect();
    let matched: Vec<CardId> = f
        .matched_cards
        .iter()
        .map(|j| {
            CardId::from_java_id(j)
                .unwrap_or_else(|| panic!("match_game_solver: matched card {j:?} has no id"))
        })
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
        values,
        priors: &priors,
    }
    .pick()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE: CardId = CardId::Offering;
    const CURSE: CardId = CardId::Doubt;
    const PARASITE: CardId = CardId::Parasite;
    const EXHUME: CardId = CardId::Exhume;
    const COMMON: CardId = CardId::PommelStrike;
    const BASH: CardId = CardId::Bash;
    const UNCOMMON: CardId = CardId::Shockwave;

    /// Curse -10 and every other card +1 (sts-automator PR #291's worth for tests B and C).
    fn table(extra: &[(CardId, f64)]) -> (MatchValues, Vec<(Kind, f64)>) {
        let mut cards: HashMap<CardId, f64> = [RARE, UNCOMMON, EXHUME, COMMON, BASH]
            .into_iter()
            .map(|c| (c, 1.0))
            .collect();
        cards.extend([(CURSE, -10.0), (PARASITE, -10.0)]);
        cards.extend(extra.iter().copied());
        let priors = Kind::ORDER
            .into_iter()
            .map(|k| (k, if k == Kind::Curse { -10.0 } else { 1.0 }))
            .collect();
        (MatchValues { floor: 0, cards }, priors)
    }

    fn pick(
        t: &(MatchValues, Vec<(Kind, f64)>),
        seen: &[Option<CardId>],
        face_down: &[bool],
        face_up: Option<usize>,
        matched: &[CardId],
        attempts: u8,
    ) -> Option<usize> {
        Board {
            ascension: 20,
            seen,
            face_down,
            face_up,
            matched,
            attempts,
            values: &t.0,
            priors: &t.1,
        }
        .pick()
    }

    #[test]
    fn fresh_board_flips_a_hidden_card() {
        assert_eq!(
            pick(&table(&[]), &[None; 12], &[true; 12], None, &[], 5),
            Some(0)
        );
    }

    #[test]
    fn known_good_pair_is_matched_on_the_last_attempt() {
        let t = table(&[]);
        let mut seen = [None; 12];
        seen[3] = Some(RARE);
        seen[7] = Some(RARE);
        let down = [true; 12];
        assert_eq!(pick(&t, &seen, &down, None, &[], 1), Some(3));
        let mut down2 = down;
        down2[3] = false;
        assert_eq!(pick(&t, &seen, &down2, Some(3), &[], 1), Some(7));
    }

    #[test]
    fn a_negative_valued_known_pair_is_not_completed() {
        // Not a curse: a card the table prices below zero is never kept while a move remains.
        let t = table(&[(RARE, -0.5)]);
        let mut seen = [None; 12];
        seen[0] = Some(RARE);
        seen[1] = Some(RARE);
        let mut down = [true; 12];
        down[0] = false;
        for a in 1..=5 {
            assert_ne!(
                pick(&t, &seen, &down, Some(0), &[], a),
                Some(1),
                "attempts {a}"
            );
        }
    }

    #[test]
    fn the_value_table_changes_the_pick() {
        // A seen curse pair, one face up, last attempt: at -10 it is never completed; priced
        // above zero (a relic that pays for curses, Du-Vu Doll-like) it is matched.
        let mut seen = [None; 12];
        seen[0] = Some(CURSE);
        seen[1] = Some(CURSE);
        seen[5] = Some(COMMON);
        let mut down = [true; 12];
        down[0] = false;
        assert_ne!(pick(&table(&[]), &seen, &down, Some(0), &[], 1), Some(1));
        let paid = table(&[(CURSE, 0.5)]);
        assert_eq!(pick(&paid, &seen, &down, Some(0), &[], 1), Some(1));
    }

    #[test]
    #[should_panic(expected = "no entry for")]
    fn a_card_the_table_does_not_price_panics() {
        let mut seen = [None; 12];
        seen[0] = Some(CardId::Anger);
        pick(&table(&[]), &seen, &[true; 12], None, &[], 5);
    }

    #[test]
    fn the_pick_is_always_face_down() {
        let t = table(&[]);
        let mut seen = [None; 10];
        seen[2] = Some(RARE);
        seen[4] = Some(CURSE);
        seen[9] = Some(BASH);
        for a in 1..=5 {
            for face_up in [None, Some(2)] {
                let mut d = [true; 10];
                if face_up.is_some() {
                    d[2] = false;
                }
                let p = pick(&t, &seen, &d, face_up, &[], a).expect("a face-down card");
                assert!(d[p], "attempts {a}, face_up {face_up:?}: {p}");
            }
        }
    }

    /// sts-automator PR #291 test C: a full event on a fixed A20 deal with positions 0 and 2
    /// (the Exhume pair) seen at the start.
    #[test]
    fn known_openings_are_matched_and_the_wanted_pair_kept() {
        let t = table(&[]);
        let mut deal = vec![
            EXHUME, PARASITE, EXHUME, UNCOMMON, CURSE, COMMON, PARASITE, BASH, UNCOMMON, CURSE,
            COMMON, BASH,
        ];
        let mut seen: Vec<Option<CardId>> = vec![None; 12];
        seen[0] = Some(EXHUME);
        seen[2] = Some(EXHUME);
        let mut down = vec![true; 12];
        let mut kept = Vec::new();
        for attempt in 0..5u8 {
            let left = 5 - attempt;
            let first = pick(&t, &seen, &down, None, &kept, left).expect("a first flip");
            let opened_known = seen[first].is_some();
            seen[first] = Some(deal[first]);
            down[first] = false;
            let second = pick(&t, &seen, &down, Some(first), &kept, left).expect("a second flip");
            assert!(down[second], "attempt {attempt}: {second} is face up");
            seen[second] = Some(deal[second]);
            if deal[first] == deal[second] {
                kept.push(deal[first]);
                // GremlinMatchGame removes a matched pair from the board (`remove_card`).
                for k in [first.max(second), first.min(second)] {
                    deal.remove(k);
                    seen.remove(k);
                    down.remove(k);
                }
            } else {
                down[first] = true;
                assert!(
                    !opened_known,
                    "attempt {attempt} opened on a known card, no match"
                );
            }
        }
        assert!(kept.contains(&EXHUME), "{kept:?}");
        assert!(!kept.contains(&PARASITE), "{kept:?}");
    }

    #[test]
    fn a_known_wanted_pair_may_be_deferred() {
        // With attempts to spare the solver explores before taking the known pair.
        let t = table(&[]);
        let mut seen = [None; 12];
        seen[0] = Some(EXHUME);
        seen[2] = Some(EXHUME);
        assert_eq!(pick(&t, &seen, &[true; 12], None, &[], 1), Some(0));
        assert_eq!(pick(&t, &seen, &[true; 12], None, &[], 5), Some(1));
    }
}
