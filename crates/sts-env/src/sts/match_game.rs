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
//! pinned by a seen card (the constructor's shuffle, :46), at A15+ with the curses by id ("Curses
//! at A15+" below).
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
//! **Curses at A15+.** The two curse draws are independent and uniform over the curse pool
//! (`returnRandomCurse`, `CardLibrary.getCurse` on `cardRng`, J:CardLibrary.java:1028-1041), so
//! with probability 1/N (N the pool's size) the board holds four copies of one curse, any two of
//! which match (the match compares ids, J:GremlinMatchGame.java:211). The solver tracks the
//! curses as ids, not categories: X (the first curse id observed) and Y (the other), each with
//! its copies seen on the board and its pairs matched. The posterior that both draws are X is
//! 1/N while at most one X copy has been observed (seen or matched), 3/(N+2) after two (both
//! hypotheses explain one copy equally; two copies are from one category with odds 1/3 when the
//! draws differ), 1 after three, and 0 once a Y is observed; a hidden curse card is X with that
//! posterior plus, when the draws differ, X's unobserved share of the hidden curses. Below A15
//! the one curse category is a category like the others.
//!
//! **Ties** go to the move that keeps information flowing: at a first flip a hidden card before a
//! seen one; at a second flip a hidden card, then a seen non-match, then a known match (so a pair
//! is completed only when that is strictly better, and a known wanted pair may be deferred to a
//! later attempt).
//!
//! **Approximation.** A hidden category is valued at its prior, not branched over its pool's
//! cards: the pick re-solves at every flip with the seen cards' own values. A curse id not yet
//! observed is worth the observed curse's entry (else the curse prior).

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
/// The A15+ curse ids X and Y (module docs "Curses at A15+"), after the categories.
const CX: usize = CATS;
const CY: usize = CATS + 1;
const GROUPS: usize = CATS + 2;
/// The curse cards an A15+ board is dealt: two draws, each with its copy.
const SPLIT_CURSE_CARDS: u8 = 4;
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

/// The board between flips: per category its status, HH (both copies unseen), RH (one seen),
/// RR (both seen) or GONE; at A15+ per curse id X, Y its copies seen on the board and its pairs
/// matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct State {
    cats: [u8; CATS],
    seen: [u8; 2],
    matched: [u8; 2],
}

/// A first flip: a hidden card, or a seen card of group `g`.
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
    values: [f64; GROUPS],
    /// The curse cards tracked as ids: [`SPLIT_CURSE_CARDS`] at A15+, else 0.
    curse_cards: u8,
    /// The curse pool's size, N.
    pool: f64,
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
    fn new(values: [f64; GROUPS], curse_cards: u8, pool: usize) -> Self {
        Self {
            values,
            curse_cards,
            pool: pool as f64,
            memo: HashMap::new(),
        }
    }

    fn observed(s: &State, i: usize) -> u8 {
        s.seen[i] + 2 * s.matched[i]
    }

    fn hidden_curses(&self, s: &State) -> u8 {
        self.curse_cards - Self::observed(s, 0) - Self::observed(s, 1)
    }

    fn hidden(&self, s: &State) -> u32 {
        let cats: u32 = s
            .cats
            .iter()
            .map(|&st| match st {
                HH => 2,
                RH => 1,
                _ => 0,
            })
            .sum();
        cats + u32::from(self.hidden_curses(s))
    }

    /// The copies of group `g` seen on the board.
    fn seen_of(s: &State, g: usize) -> u8 {
        match g {
            CX | CY => s.seen[g - CX],
            _ => match s.cats[g] {
                RH => 1,
                RR => 2,
                _ => 0,
            },
        }
    }

    fn seen_total(s: &State) -> u32 {
        (0..GROUPS).map(|g| u32::from(Self::seen_of(s, g))).sum()
    }

    /// The posterior that both curse draws are X (module docs "Curses at A15+").
    fn p_same(&self, s: &State) -> f64 {
        if Self::observed(s, 1) > 0 {
            return 0.0;
        }
        match Self::observed(s, 0) {
            0 | 1 => 1.0 / self.pool,
            2 => 3.0 / (self.pool + 2.0),
            _ => 1.0,
        }
    }

    /// Per curse id X, Y, the probability that a hidden curse card is that id.
    fn curse_odds(&self, s: &State) -> [f64; 2] {
        let (tx, ty) = (Self::observed(s, 0), Self::observed(s, 1));
        if tx == 0 {
            return [1.0, 0.0];
        }
        let p = self.p_same(s);
        let hc = f64::from(self.hidden_curses(s));
        [
            p + (1.0 - p) * f64::from(2u8.saturating_sub(tx)) / hc,
            (1.0 - p) * f64::from(2u8.saturating_sub(ty)) / hc,
        ]
    }

    /// A hidden card's group and its probability, the categories first.
    fn hidden_outcomes(&self, s: &State) -> Vec<(usize, f64)> {
        let h = self.hidden(s) as f64;
        let mut out = Vec::with_capacity(GROUPS);
        for c in 0..CATS {
            match s.cats[c] {
                HH => out.push((c, 2.0 / h)),
                RH => out.push((c, 1.0 / h)),
                _ => {}
            }
        }
        let hc = self.hidden_curses(s);
        if hc > 0 {
            let odds = self.curse_odds(s);
            for (i, q) in odds.into_iter().enumerate() {
                if q > 0.0 {
                    out.push((CX + i, f64::from(hc) / h * q));
                }
            }
        }
        out
    }

    /// `s` with one more copy of group `g` seen.
    fn reveal(s: &State, g: usize) -> State {
        let mut t = *s;
        match g {
            CX | CY => t.seen[g - CX] += 1,
            _ => t.cats[g] = if s.cats[g] == HH { RH } else { RR },
        }
        t
    }

    /// `s` with a pair of group `g` matched, `from_seen` of its copies seen before.
    fn take_pair(s: &State, g: usize, from_seen: u8) -> State {
        let mut t = *s;
        match g {
            CX | CY => {
                t.seen[g - CX] -= from_seen;
                t.matched[g - CX] += 1;
            }
            _ => t.cats[g] = GONE,
        }
        t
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
        if self.hidden(s) > 0 {
            let mut ev = 0.0;
            for (g, p) in self.hidden_outcomes(s) {
                ev += p * self.after_first(&Self::reveal(s, g), g, a);
            }
            out.push((First::Hidden, ev));
        }
        for g in 0..GROUPS {
            if Self::seen_of(s, g) > 0 {
                out.push((First::Seen(g), self.after_first(s, g, a)));
            }
        }
        out
    }

    /// The value once a card of group `g` is face up (counted seen in `s`).
    fn after_first(&mut self, s: &State, g: usize, a: u8) -> f64 {
        let options = self.second_options(s, g, a);
        argmax(&options).map_or(0.0, |(_, v)| v)
    }

    fn second_options(&mut self, s: &State, g: usize, a: u8) -> Vec<(Second, f64)> {
        let mut out = Vec::new();
        let h = self.hidden(s);
        let up_seen = Self::seen_of(s, g);
        if h > 0 {
            let mut ev = 0.0;
            if g < CATS && s.cats[g] == RH {
                ev += (self.values[g] + self.value(Self::take_pair(s, g, 1), a - 1)) / h as f64;
            }
            for (d, p) in self.hidden_outcomes(s) {
                if d == g && g < CATS {
                    continue;
                }
                ev += p * if d == g {
                    self.values[g] + self.value(Self::take_pair(s, g, 1), a - 1)
                } else {
                    self.value(Self::reveal(s, d), a - 1)
                };
            }
            out.push((Second::Hidden, ev));
        }
        if Self::seen_total(s) > u32::from(up_seen) {
            out.push((Second::Waste, self.value(*s, a - 1)));
        }
        if up_seen >= 2 {
            out.push((
                Second::Match,
                self.values[g] + self.value(Self::take_pair(s, g, 2), a - 1),
            ));
        }
        out
    }
}

/// One solver flip of the played episode ([`super::StsGame::match_game_trace`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SolverFlip {
    /// The flip's index in the episode's engine inputs.
    pub at: usize,
    /// The board position flipped.
    pub pick: usize,
    /// [`Board::values`] at the flip.
    pub values: Vec<Option<f64>>,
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
    /// The curse pool's size ([`Kind::pool`]): each curse draw is uniform over it.
    pub curse_pool: usize,
}

/// A category on the board: the seen card that pins it, if any, and its status.
#[derive(Clone, Copy, Debug)]
struct Cat {
    kind: Kind,
    id: Option<CardId>,
    status: u8,
}

impl Board<'_> {
    /// Whether the curses are tracked as ids X, Y (A15+, two curse draws), not as a category.
    fn split_curses(&self) -> bool {
        Kind::Curse.categories(self.ascension) == 2
    }

    fn copies_seen(&self, id: CardId) -> usize {
        self.seen.iter().filter(|&&s| s == Some(id)).count()
    }

    fn categories(&self) -> Vec<Cat> {
        let split = self.split_curses();
        let tracked = |kind: Kind| !(split && kind == Kind::Curse);
        let mut remaining = [0u32; 6];
        for k in Kind::ORDER.into_iter().filter(|&k| tracked(k)) {
            remaining[k as usize] = k.categories(self.ascension);
        }
        for &id in self.matched {
            let k = Kind::of(id) as usize;
            remaining[k] = remaining[k].saturating_sub(1);
        }
        let mut ids: Vec<CardId> = self
            .seen
            .iter()
            .flatten()
            .copied()
            .filter(|&id| tracked(Kind::of(id)))
            .collect();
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

    /// At A15+, the curse ids X and Y (module docs "Curses at A15+"): X the first curse seen
    /// on the board, else the first matched; their seen copies and matched pairs.
    fn curses(&self) -> ([Option<CardId>; 2], [u8; 2], [u8; 2]) {
        let mut ids = [None; 2];
        let (mut seen, mut matched) = ([0u8; 2], [0u8; 2]);
        if !self.split_curses() {
            return (ids, seen, matched);
        }
        let on_board = self.seen.iter().flatten().map(|&id| (id, true));
        let gone = self.matched.iter().map(|&id| (id, false));
        for (id, here) in on_board.chain(gone) {
            if Kind::of(id) != Kind::Curse {
                continue;
            }
            let i = match ids.iter().position(|&x| x == Some(id)) {
                Some(i) => i,
                None => {
                    let i = ids.iter().position(Option::is_none).unwrap_or_else(|| {
                        panic!("match_game_solver: three curse ids observed on one board")
                    });
                    ids[i] = Some(id);
                    i
                }
            };
            if here {
                seen[i] += 1;
            } else {
                matched[i] += 1;
            }
        }
        let observed = |i: usize| seen[i] + 2 * matched[i];
        assert!(
            observed(0) + observed(1) <= SPLIT_CURSE_CARDS
                && (observed(1) == 0 || observed(0).max(observed(1)) <= 2),
            "match_game_solver: curses observed {seen:?} seen, {matched:?} matched pairs"
        );
        (ids, seen, matched)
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

    /// The solver over this board: its state, each group's card id, and the attempts left.
    fn solve(&self) -> Solve {
        let cats = self.categories();
        let (curse_ids, curse_seen, curse_matched) = self.curses();
        let mut state = State {
            cats: [GONE; CATS],
            seen: curse_seen,
            matched: curse_matched,
        };
        let mut values = [0.0; GROUPS];
        let mut ids = [None; GROUPS];
        for (i, c) in cats.iter().enumerate() {
            state.cats[i] = c.status;
            values[i] = self.value_of(c);
            ids[i] = c.id;
        }
        let unknown_curse =
            curse_ids[0].map_or_else(|| self.prior(Kind::Curse), |id| self.values.of(id));
        for i in 0..2 {
            ids[CX + i] = curse_ids[i];
            values[CX + i] = curse_ids[i].map_or(unknown_curse, |id| self.values.of(id));
        }
        let curse_cards = if self.split_curses() {
            SPLIT_CURSE_CARDS
        } else {
            0
        };
        Solve {
            solver: Solver::new(values, curse_cards, self.curse_pool),
            state,
            ids,
            a: self.attempts.max(1),
        }
    }

    /// The face-up first card's id and its group, with an attempt in progress.
    fn up(&self, sv: &Solve) -> Option<(CardId, usize)> {
        let up = self
            .face_up
            .and_then(|p| self.seen.get(p).copied().flatten())?;
        let g = (0..GROUPS)
            .filter(|&i| sv.ids[i] == Some(up))
            .max_by_key(|&i| Solver::seen_of(&sv.state, i))
            .expect("the face-up card's group");
        Some((up, g))
    }

    /// The solver's pick: the board position to flip; `None` when no card is face down.
    pub fn pick(&self) -> Option<usize> {
        let mut sv = self.solve();
        let hidden_pos = self.lowest(|i| self.seen[i].is_none());
        match self.up(&sv) {
            Some((up, g)) => {
                let options = sv.solver.second_options(&sv.state, g, sv.a);
                match argmax(&options).map(|(m, _)| m)? {
                    Second::Match => self.lowest(|i| self.seen[i] == Some(up)),
                    Second::Hidden => hidden_pos,
                    Second::Waste => self.lowest(|i| self.seen[i].is_some_and(|id| id != up)),
                }
            }
            None => {
                let options = sv.solver.first_options(&sv.state, sv.a);
                match argmax(&options).map(|(m, _)| m)? {
                    First::Hidden => hidden_pos,
                    First::Seen(g) => self.lowest(|i| self.seen[i] == sv.ids[g]),
                }
            }
        }
    }

    /// Per board position, the event's value if that card is flipped next: the matched pairs'
    /// worth plus the solver's expected gains to come under that flip (the option [`Board::pick`]
    /// weighs for it, so the pick holds the maximum); `None` for a card not face down.
    pub fn values(&self) -> Vec<Option<f64>> {
        let mut sv = self.solve();
        let kept: f64 = self.matched.iter().map(|&id| self.values.of(id)).sum();
        let mut out = vec![None; self.face_down.len()];
        match self.up(&sv) {
            Some((up, g)) => {
                let options = sv.solver.second_options(&sv.state, g, sv.a);
                let of = |m: Second| options.iter().find(|(x, _)| *x == m).map(|&(_, v)| v);
                for (i, v) in out.iter_mut().enumerate() {
                    if !self.face_down[i] {
                        continue;
                    }
                    *v = match self.seen[i] {
                        None => of(Second::Hidden),
                        Some(id) if id == up => of(Second::Match),
                        Some(_) => of(Second::Waste),
                    };
                }
            }
            None => {
                let options = sv.solver.first_options(&sv.state, sv.a);
                for (i, v) in out.iter_mut().enumerate() {
                    if !self.face_down[i] {
                        continue;
                    }
                    *v = options
                        .iter()
                        .filter(|(m, _)| match (*m, self.seen[i]) {
                            (First::Hidden, None) => true,
                            (First::Seen(g), Some(id)) => sv.ids[g] == Some(id),
                            _ => false,
                        })
                        .map(|&(_, v)| v)
                        .reduce(f64::max);
                }
            }
        }
        for v in out.iter_mut().flatten() {
            *v += kept;
        }
        out
    }
}

/// [`Board`]'s solver, built once per pick.
struct Solve {
    solver: Solver,
    state: State,
    ids: [Option<CardId>; GROUPS],
    a: u8,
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
    with_board(g, values, |b| b.pick()).flatten()
}

/// [`Board::values`] for the game's Match and Keep board (`None` off the event); panics as
/// [`solver_pick`] does.
pub fn solver_values(g: &Game, values: Option<&MatchValues>) -> Option<Vec<Option<f64>>> {
    with_board(g, values, |b| b.values())
}

fn with_board<T>(
    g: &Game,
    values: Option<&MatchValues>,
    f: impl FnOnce(&Board<'_>) -> T,
) -> Option<T> {
    let Some(EventData::MatchAndKeep(ev)) = g.room.event.as_deref().map(|e| &e.data) else {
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
    let pools = pools(g);
    let priors: Vec<(Kind, f64)> = pools
        .iter()
        .map(|(k, pool)| (*k, values.prior(pool, *k)))
        .collect();
    let curse_pool = pools
        .iter()
        .find(|(k, _)| *k == Kind::Curse)
        .map_or(0, |(_, pool)| pool.len());
    let seen: Vec<Option<CardId>> = ev
        .cards
        .iter()
        .zip(&ev.revealed)
        .map(|(&c, &r)| r.then(|| g.cards[c].id))
        .collect();
    let matched: Vec<CardId> = ev
        .matched_cards
        .iter()
        .map(|j| {
            CardId::from_java_id(j)
                .unwrap_or_else(|| panic!("match_game_solver: matched card {j:?} has no id"))
        })
        .collect();
    let face_up = if ev.card_flipped {
        ev.chosen_card
            .and_then(|c| ev.cards.iter().position(|&x| x == c))
    } else {
        None
    };
    Some(f(&Board {
        ascension: g.ascension_level,
        seen: &seen,
        face_down: &ev.flipped,
        face_up,
        matched: &matched,
        attempts: ev.attempt_count.clamp(0, u8::MAX as i32) as u8,
        values,
        priors: &priors,
        curse_pool,
    }))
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

    /// The size of the curse pool on an Ironclad board (`card_library::curses`).
    const CURSE_POOL: usize = 10;

    fn pick(
        t: &(MatchValues, Vec<(Kind, f64)>),
        seen: &[Option<CardId>],
        face_down: &[bool],
        face_up: Option<usize>,
        matched: &[CardId],
        attempts: u8,
    ) -> Option<usize> {
        pick_at(20, t, seen, face_down, face_up, matched, attempts)
    }

    fn pick_at(
        ascension: i32,
        t: &(MatchValues, Vec<(Kind, f64)>),
        seen: &[Option<CardId>],
        face_down: &[bool],
        face_up: Option<usize>,
        matched: &[CardId],
        attempts: u8,
    ) -> Option<usize> {
        Board {
            ascension,
            seen,
            face_down,
            face_up,
            matched,
            attempts,
            values: &t.0,
            priors: &t.1,
            curse_pool: CURSE_POOL,
        }
        .pick()
    }

    /// A seen curse pair with one copy face up, a seen common, last attempt. At A15+ both curse
    /// draws may be this curse, so a blind second flip can match a third copy: the solver wastes
    /// the flip on the common. Below A15 the curse pair is the only curse, so the blind flip is
    /// free and may complete the common.
    #[test]
    fn a_blind_flip_can_match_a_duplicate_curse_draw() {
        let t = table(&[]);
        let mut seen = [None; 12];
        seen[0] = Some(CURSE);
        seen[3] = Some(CURSE);
        seen[5] = Some(COMMON);
        let mut down = [true; 12];
        down[0] = false;
        assert_eq!(pick(&t, &seen, &down, Some(0), &[], 1), Some(5));
        assert_eq!(pick_at(14, &t, &seen, &down, Some(0), &[], 1), Some(1));
    }

    /// Board::curses reads a matched curse pair as two observed copies of X.
    #[test]
    fn a_matched_curse_pair_pins_x() {
        let t = table(&[]);
        let seen = [None; 10];
        let board = Board {
            ascension: 20,
            seen: &seen,
            face_down: &[true; 10],
            face_up: None,
            matched: &[CURSE],
            attempts: 4,
            values: &t.0,
            priors: &t.1,
            curse_pool: CURSE_POOL,
        };
        assert_eq!(board.curses(), ([Some(CURSE), None], [0, 0], [1, 0]));
    }

    /// The solver's curse odds equal the engine deal's posterior: two i.i.d. uniform draws over
    /// a pool of `n`, each dealt twice, the four curse cards in a uniform order; conditioned on
    /// the ids of the first curse cards observed, the next one's id.
    #[test]
    fn the_curse_odds_match_the_deal_by_enumeration() {
        const ORDERS: [[usize; 4]; 6] = [
            [0, 0, 1, 1],
            [0, 1, 0, 1],
            [0, 1, 1, 0],
            [1, 0, 0, 1],
            [1, 0, 1, 0],
            [1, 1, 0, 0],
        ];
        let observations: [&[usize]; 7] = [
            &[],
            &[0],
            &[0, 0],
            &[0, 1],
            &[0, 0, 0],
            &[0, 0, 1],
            &[0, 1, 0],
        ];
        for n in [2usize, 3, 10] {
            for obs in observations {
                let mut next = [0.0f64; 2];
                for d0 in 0..n {
                    for d1 in 0..n {
                        for order in ORDERS {
                            let ids = order.map(|k| [d0, d1][k]);
                            let x = ids[0];
                            let fits = obs.iter().zip(&ids).all(|(&o, &id)| match o {
                                0 => id == x,
                                _ => id != x,
                            });
                            if !fits {
                                continue;
                            }
                            let nxt = ids[obs.len()];
                            let k = usize::from(nxt != x);
                            next[k] += 1.0;
                        }
                    }
                }
                let total = next[0] + next[1];
                let mut seen = [0u8; 2];
                for &o in obs {
                    seen[o] += 1;
                }
                let solver = Solver::new([0.0; GROUPS], SPLIT_CURSE_CARDS, n);
                let state = State {
                    cats: [GONE; CATS],
                    seen,
                    matched: [0; 2],
                };
                let odds = solver.curse_odds(&state);
                for i in 0..2 {
                    assert!(
                        (odds[i] - next[i] / total).abs() < 1e-12,
                        "n {n} obs {obs:?}: solver {odds:?}, deal {:?}",
                        next.map(|v| v / total)
                    );
                }
            }
        }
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

    /// [`Board::values`] at every flip of the test C deal (at A14 a colorless pair for Parasite's):
    /// a value on each face-down card alone, and the pick holds the maximum.
    #[test]
    fn the_pick_holds_the_maximum_value() {
        let t = table(&[(CardId::Finesse, 0.5)]);
        for (ascension, second) in [(20, PARASITE), (14, CardId::Finesse)] {
            let mut deal = vec![
                EXHUME, second, EXHUME, UNCOMMON, CURSE, COMMON, second, BASH, UNCOMMON, CURSE,
                COMMON, BASH,
            ];
            let mut seen: Vec<Option<CardId>> = vec![None; 12];
            seen[0] = Some(EXHUME);
            seen[2] = Some(EXHUME);
            let mut down = vec![true; 12];
            let mut kept = Vec::new();
            let mut flip = |seen: &[Option<CardId>], down: &[bool], up, kept: &[CardId], a| {
                let board = Board {
                    ascension,
                    seen,
                    face_down: down,
                    face_up: up,
                    matched: kept,
                    attempts: a,
                    values: &t.0,
                    priors: &t.1,
                    curse_pool: CURSE_POOL,
                };
                let p = board.pick().expect("a pick");
                let values = board.values();
                for (i, v) in values.iter().enumerate() {
                    assert_eq!(v.is_some(), down[i], "A{ascension} position {i}: {values:?}");
                }
                let best = values.iter().flatten().copied().fold(f64::MIN, f64::max);
                assert!(
                    values[p].expect("the pick's value") >= best - TIE,
                    "A{ascension}: pick {p} in {values:?}"
                );
                p
            };
            for attempt in 0..5u8 {
                let left = 5 - attempt;
                let first = flip(&seen, &down, None, &kept, left);
                seen[first] = Some(deal[first]);
                down[first] = false;
                let second = flip(&seen, &down, Some(first), &kept, left);
                seen[second] = Some(deal[second]);
                if deal[first] == deal[second] {
                    kept.push(deal[first]);
                    for k in [first.max(second), first.min(second)] {
                        deal.remove(k);
                        seen.remove(k);
                        down.remove(k);
                    }
                } else {
                    down[first] = true;
                }
            }
        }
    }

    /// On the last attempt with a rare face up and its copy seen: the copy is worth the kept pair
    /// plus the rare, a hidden card the kept pair alone (it cannot be a rare, and no attempt
    /// follows), the face-up card nothing.
    #[test]
    fn values_count_the_kept_pairs_and_the_flip_to_come() {
        let t = table(&[]);
        let mut seen = [None; 12];
        seen[3] = Some(RARE);
        seen[7] = Some(RARE);
        let mut down = [true; 12];
        down[3] = false;
        let board = Board {
            ascension: 20,
            seen: &seen,
            face_down: &down,
            face_up: Some(3),
            matched: &[EXHUME],
            attempts: 1,
            values: &t.0,
            priors: &t.1,
            curse_pool: CURSE_POOL,
        };
        let v = board.values();
        assert_eq!(v[3], None);
        assert!((v[7].unwrap() - 2.0).abs() < 1e-12, "{v:?}");
        assert!((v[0].unwrap() - 1.0).abs() < 1e-12, "{v:?}");
    }
}
