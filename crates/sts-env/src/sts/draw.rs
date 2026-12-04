//! The draw odds and the next turn's sampled hands (schema 1.21, the user's design of 2026-10-14;
//! `schema::cd`, `schema::nh`; notes/design.md "Draw-odds features"). The combat policy sees the
//! draw pile as grouped card rows with a `count` but cannot do the arithmetic over them; these are
//! rough summaries of it, computed from the public view only (the pile's size, the multiset of its
//! cards at no public position, the public positions, the hand, the discard pile).
//!
//! - **`cards_draw`** (per draw-pile row): the probability that a copy of the row's card is among
//!   the next D, D + 3 and 2D cards drawn from the draw pile alone (D = `next_draw`:
//!   `gameHandSize` as it stands at the decision, which is what the next turn's start draws, Draw
//!   Reduction included: the turn start reads it into its DrawCardAction before the stack's
//!   end-of-round removal, queued just before, runs; `view::PublicView::next_draw`). A card at a
//!   public position is drawn at that position (0 or 1). The cards at no public position fill the
//!   pile's other slots in a uniformly random order, so for a group of `c` copies among `N` such
//!   cards, with `u` such slots among the first `h` positions, `1 - C(N - c, u) / C(N, u)` =
//!   `1 - prod_{i < c} (N - u - i) / (N - i)` ([`p_any`], float64), stored in units of 1/10000
//!   ([`unit`]). The product is incremental in `c`, so each horizon's odds for every count up to
//!   the largest group's come from one running product per observation ([`OddsTable`]), the
//!   same float operations in the same order as [`p_any`]'s. The pile is all drawn when `h`
//!   is at least its size (10000 on every row). This is the exact law where the public positions
//!   are a top prefix (the user's wording: the horizon and the pile both shrink by the known
//!   cards); a known card below the horizon's end (an `addToBottom`, or a push of unknown cards on
//!   top of a known one) takes none of the horizon's slots, which the slot count handles.
//! - **`next_hand`**: D (as above), then the min and max over [`SAMPLES`] sampled hands of four card-value
//!   totals ([`totals`]). A hand ([`DrawScratch::write`]): the current hand's cards that stay
//!   (the retain flag; under Runic Pyramid or the Equilibrium power, the same test in
//!   J:actions/common/DiscardAtEndOfTurnAction.java:33, every card but an ethereal one, which exhausts:
//!   DiscardAtEndOfTurnAction moves a retained card out of the hand before the ethereal exhaust,
//!   so a retained card stays whatever its flags), then D draws while the hand holds fewer than 10:
//!   a public position's card where the draw's position is public, else one drawn uniformly
//!   without replacement from the pile's cards at no public position; once the pile is spent, from
//!   the reshuffle pool (the discard pile and the hand's cards the turn's end discards) uniformly
//!   without replacement. Card values ([`sim_card`]): base block (above 0), base damage (above 0)
//!   times the hit count ([`hit_count`]: Twin Strike 2, Eviscerate 3, Riddle with Holes 5; Pummel
//!   and the other loops to a magic number theirs; the encoding's typed `hits` in
//!   `spec_data.CARD_EFFECTS`, every class's; else 1), an X-cost card at
//!   `energy_master` (its values times it: Whirlwind's hits). No power, relic, enemy or play-order
//!   effect (Body Slam's damage is its `base_damage` column; Heavy Blade's Strength multiplier and
//!   Perfected Strike's bonus are not counted).
//! - **The sampler** is SplitMix64 seeded by [`SAMPLER_SEED`] at every observation, over the
//!   public multisets in a canonical order: the draw pile's cards at no public position in their
//!   sorted card-key order (`PileView::sorted_keys`, the groups' order) and the reshuffle pool
//!   sorted by card value; never a pile's own order. Each hand is a partial Fisher-Yates on the
//!   arrays as the previous hand left them (any starting order gives a uniform sample, and the
//!   arrays are a deterministic function of the public state), so nothing is copied or reset.
//!   Two states that differ only in the hidden draw order give the same bytes.
//!
//! **Cost**: no allocation once warmed up (the vectors are reserved at the first combat
//! observation and keep their capacity; a game that never fights, a search-pool slot among them,
//! holds none); per combat
//! observation three running products as long as the largest group's count for the odds, 10 hands
//! of at most 10 draws (one 128-bit multiply each) and two 0/1 knapsacks of at most 10 items over
//! `energy_master + 1` energies per hand. The reshuffle pool (the discard pile and the hand's
//! discards, sorted) is built only when the pile is shorter than D, the one case a hand reaches it.
//! Measured with `tests/it/draw_bench.rs` (notes/design.md "Draw-odds features").

use super::encode::CardRow;
use crate::buffers::ObsRow;
use crate::layout::{CARD_ROWS, MAX_HAND};
use crate::schema::{
    CARD_B_COLS, CARD_COLS, CARD_DRAW_COLS, DRAW_P_UNIT, Loc, NEXT_HAND, cb, cc, nh,
};
use crate::seed::SplitMix;
use sts_engine::generated::ids::CardId;

/// The sampler's seed (the user's constant), restarted at every observation.
pub const SAMPLER_SEED: u64 = 19_930_101;
/// Hands sampled per observation.
pub const SAMPLES: usize = 10;
/// The hand's card limit (`BaseMod.MAX_HAND_SIZE`, J:actions/common/DrawCardAction.java: a draw
/// into a full hand stops).
pub const HAND_LIMIT: usize = 10;
/// The cards the two vectors are reserved for at the first combat observation (a larger pile grows
/// them once).
const RESERVE: usize = 128;
/// The most energy the knapsack covers (`energy_master` is clamped to it).
pub const MAX_ENERGY: usize = 20;
/// `cost` of an X-cost card and of an unplayable one (Java's `-1` and `-2`).
pub const COST_X: i16 = -1;
pub const COST_UNPLAYABLE: i16 = -2;

const _: () = assert!(HAND_LIMIT == MAX_HAND);

/// A card as the sampler counts it: its next-turn cost and its card-value block and attack
/// (saturated to `i16`; six bytes, so a search-pool slot's scratch stays small).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimCard {
    pub cost: i16,
    pub block: i16,
    pub attack: i16,
}

/// The hits of one play at card values (`spec_data.CARD_EFFECTS`' typed `hits`, every class's):
/// Twin Strike, Dagger Spray, Glass Knife and Flying Sleeves 2, Eviscerate 3, Riddle with Holes
/// 5 (each `use` queues that many damage actions: J:cards/red/TwinStrike.java,
/// green/DaggerSpray.java, green/GlassKnife.java, purple/FlyingSleeves.java,
/// green/Eviscerate.java, green/RiddleWithHoles.java); Pummel, Sword Boomerang, Rip and Tear,
/// Ragnarok, Tantrum and Expunger their magic number (a loop to `magicNumber`); every other card
/// 1 (an X-cost card's hits are [`sim_card`]'s multiplier; the hits a combat's state decides,
/// Thunder Strike's Lightning, Barrage's orbs, Finisher's attacks, Flechettes' skills, Bowling
/// Bash's enemies, Bane's poison, are not counted, as the encoding types none).
pub fn hit_count(card_id: i16, magic: i16) -> i32 {
    let id = usize::try_from(card_id - 1)
        .ok()
        .and_then(CardId::from_index);
    match id {
        Some(
            CardId::TwinStrike | CardId::DaggerSpray | CardId::GlassKnife | CardId::FlyingSleeves,
        ) => 2,
        Some(CardId::Eviscerate) => 3,
        Some(CardId::RiddleWithHoles) => 5,
        Some(
            CardId::Pummel
            | CardId::SwordBoomerang
            | CardId::RipAndTear
            | CardId::Ragnarok
            | CardId::Tantrum
            | CardId::Expunger,
        ) => (magic as i32).max(0),
        _ => 1,
    }
}

/// A card row's sampler values (module docs), with an X-cost card at `energy` (`energy_master`).
pub fn sim_card(r: &CardRow, energy: i32) -> SimCard {
    let cost = r.a[cc::COST];
    let mult = if cost == COST_X { energy.max(0) } else { 1 };
    let base_block = r.a[cc::BASE_BLOCK] as i32;
    let base_damage = r.a[cc::BASE_DAMAGE] as i32;
    let hits = hit_count(r.a[cc::CARD_ID], r.a[cc::MAGIC]);
    let sat = super::encode::sat16;
    SimCard {
        cost,
        block: if base_block > 0 {
            sat(base_block.saturating_mul(mult))
        } else {
            0
        },
        attack: if base_damage > 0 {
            sat(base_damage.saturating_mul(hits).saturating_mul(mult))
        } else {
            0
        },
    }
}

/// `P(at least one of c copies among the first u of N cards in a uniformly random order)` =
/// `1 - C(N - c, u) / C(N, u)` = `1 - prod_{i < c} (N - u - i) / (N - i)`, in float64 (module
/// docs); [`OddsTable`] computes the same product incrementally.
pub fn p_any(n: u32, c: u32, u: u32) -> f64 {
    if c == 0 || u == 0 || n == 0 {
        return 0.0;
    }
    if u >= n || c > n - u {
        return 1.0;
    }
    let mut q = 1.0f64;
    for i in 0..c {
        q *= (n - u - i) as f64 / (n - i) as f64;
    }
    1.0 - q
}

/// Counts whose odds [`OddsTable`] keeps (a larger group's are computed alone, by [`p_any`]).
const ODDS_CACHE: usize = 32;

/// One horizon's odds by count, [`unit`]s of [`p_any`]`(n, c, u)` for `c` up to [`ODDS_CACHE`],
/// filled on demand from one running product (the same float operations as [`p_any`]'s loop).
#[derive(Clone, Copy, Debug)]
pub struct OddsTable {
    n: u32,
    u: u32,
    /// The counts filled so far, and the running product of the first `upto` factors.
    upto: u32,
    q: f64,
    units: [i16; ODDS_CACHE + 1],
}

impl OddsTable {
    pub fn new(n: u32, u: u32) -> OddsTable {
        OddsTable {
            n,
            u,
            upto: 0,
            q: 1.0,
            units: [0; ODDS_CACHE + 1],
        }
    }

    /// `unit(p_any(n, c, u))`.
    pub fn get(&mut self, c: u32) -> i16 {
        let (n, u) = (self.n, self.u);
        if c == 0 || u == 0 || n == 0 {
            return 0;
        }
        if u >= n || c > n - u {
            return DRAW_P_UNIT;
        }
        if c as usize > ODDS_CACHE {
            return unit(p_any(n, c, u));
        }
        while self.upto < c {
            let i = self.upto;
            self.q *= (n - u - i) as f64 / (n - i) as f64;
            self.upto += 1;
            self.units[self.upto as usize] = unit(1.0 - self.q);
        }
        self.units[c as usize]
    }
}

/// A probability in `cards_draw`'s units (1/10000, rounded to nearest).
pub fn unit(p: f64) -> i16 {
    (p * DRAW_P_UNIT as f64).round() as i16
}

/// One hand's four totals (`next_hand`'s order): all the block, all the attack, and the best block
/// and attack within `energy` (two 0/1 knapsacks over the cards' costs; an X-cost card costs all
/// of `energy`, an unplayable one or one costing more than `energy` is skipped).
pub fn totals(hand: &[SimCard], energy: usize) -> [i32; 4] {
    let e = energy.min(MAX_ENERGY);
    let mut blk = [0i32; MAX_ENERGY + 1];
    let mut atk = [0i32; MAX_ENERGY + 1];
    let (mut tb, mut ta) = (0i32, 0i32);
    for c in hand {
        let (b, a) = (c.block as i32, c.attack as i32);
        tb += b;
        ta += a;
        if c.cost < COST_X || (b <= 0 && a <= 0) {
            continue;
        }
        let w = if c.cost == COST_X { e } else { c.cost as usize };
        if w > e {
            continue;
        }
        // Both values are at least 0 and the best within x never falls as x grows, so a card's 0
        // leaves its knapsack as it is: no branch.
        for x in (w..=e).rev() {
            blk[x] = blk[x].max(blk[x - w] + b);
            atk[x] = atk[x].max(atk[x - w] + a);
        }
    }
    [tb, ta, blk[e], atk[e]]
}

/// The encoder's reusable state for the two tables (no allocation once warmed up). The encoder
/// calls [`Self::begin`], then [`Self::known`] for each draw-pile card at a public position,
/// [`Self::hand`] for each hand card, [`Self::unknown_from`] with the draw pile's sorted keys,
/// [`Self::discard_from`] with the discard pile's, and [`Self::write`] once the card rows are
/// written.
#[derive(Clone, Debug)]
pub struct DrawScratch {
    /// The draw pile's cards at no public position, in canonical order.
    unknown: Vec<SimCard>,
    /// The reshuffle pool: the discard pile and the hand's cards the turn's end discards.
    pool: Vec<SimCard>,
    /// The draw pile's public positions within the first [`HAND_LIMIT`] (the most a hand draws).
    known: [Option<SimCard>; HAND_LIMIT],
    /// The hand's cards that stay, in hand order.
    kept: [SimCard; HAND_LIMIT],
    kept_n: usize,
    /// D, D + 3 and 2D.
    horizons: [u32; CARD_DRAW_COLS],
    /// Public positions below each horizon, and in all.
    known_below: [u32; CARD_DRAW_COLS],
    known_n: u32,
    draw: u32,
    energy: i32,
    /// The draw pile is shorter than D: a hand reaches the reshuffle pool (else it is not built).
    short: bool,
}

impl Default for DrawScratch {
    fn default() -> Self {
        DrawScratch::new()
    }
}

impl DrawScratch {
    pub fn new() -> DrawScratch {
        DrawScratch {
            unknown: Vec::new(),
            pool: Vec::new(),
            known: [None; HAND_LIMIT],
            kept: [SimCard::default(); HAND_LIMIT],
            kept_n: 0,
            horizons: [0; CARD_DRAW_COLS],
            known_below: [0; CARD_DRAW_COLS],
            known_n: 0,
            draw: 0,
            energy: 0,
            short: false,
        }
    }

    /// A combat observation's start: D (`next_draw`, negative read as 0), `energy_master` and the
    /// draw pile's size. The first one reserves the two vectors (module docs: "Cost").
    pub fn begin(&mut self, draw: i32, energy_master: i32, pile: usize) {
        if self.unknown.capacity() == 0 {
            self.unknown.reserve(RESERVE);
            self.pool.reserve(RESERVE);
        }
        let d = draw.max(0) as u32;
        self.short = pile < d as usize;
        self.unknown.clear();
        self.pool.clear();
        self.known = [None; HAND_LIMIT];
        self.kept_n = 0;
        self.horizons = [d, d + 3, 2 * d];
        self.known_below = [0; CARD_DRAW_COLS];
        self.known_n = 0;
        self.draw = d;
        self.energy = energy_master;
    }

    /// A draw-pile card at public position `pos` (its row at DRAW).
    pub fn known(&mut self, r: &CardRow, pos: u32) {
        self.known_n += 1;
        for (k, &h) in self.horizons.iter().enumerate() {
            self.known_below[k] += (pos < h) as u32;
        }
        if let Some(slot) = self.known.get_mut(pos as usize) {
            *slot = Some(sim_card(r, self.energy));
        }
    }

    /// A hand card (its row at HAND): it stays (the retain flag; under Runic Pyramid or the
    /// Equilibrium power, `runic_pyramid`, unless
    /// ethereal), exhausts (ethereal) or joins the reshuffle pool (module docs).
    pub fn hand(&mut self, r: &CardRow, runic_pyramid: bool) {
        let ethereal = r.b[cb::ETHEREAL] != 0;
        let stays = r.b[cb::RETAIN] != 0 || (runic_pyramid && !ethereal);
        let c = sim_card(r, self.energy);
        if stays {
            if self.kept_n < HAND_LIMIT {
                self.kept[self.kept_n] = c;
                self.kept_n += 1;
            }
        } else if !ethereal && self.short {
            self.pool.push(c);
        }
    }

    /// The draw pile's cards at no public position (`PileView::sorted_keys`' keys, sorted).
    pub fn unknown_from(&mut self, keys: &[CardRow]) {
        let e = self.energy;
        self.unknown.extend(keys.iter().map(|r| sim_card(r, e)));
    }

    /// The discard pile's cards (its sorted keys), when a hand can reach them (`short`).
    pub fn discard_from(&mut self, keys: &[CardRow]) {
        if !self.short {
            return;
        }
        let e = self.energy;
        self.pool.extend(keys.iter().map(|r| sim_card(r, e)));
    }

    /// Writes `cards_draw` on the draw-pile rows of `obs.cards` (written before, every one within
    /// `rows`) and `next_hand`, for a draw pile of `pile` cards.
    pub fn write(&mut self, obs: &mut ObsRow<'_>, pile: usize, rows: std::ops::Range<usize>) {
        let n = pile as u32;
        let nu = n.saturating_sub(self.known_n);
        let mut odds = [0, 1, 2].map(|k| {
            let h = self.horizons[k];
            OddsTable::new(nu, h.saturating_sub(self.known_below[k]))
        });
        for r in rows.start.max(MAX_HAND)..rows.end.min(CARD_ROWS) {
            let a = &obs.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
            if a[cc::LOC] != Loc::Draw as i16 {
                continue;
            }
            let at_pos = obs.cards_b[r * CARD_B_COLS + cb::POS_KNOWN] != 0;
            let (pos, count) = (a[cc::POS].max(0) as u32, a[cc::COUNT].max(0) as u32);
            let x = &mut obs.cards_draw[r * CARD_DRAW_COLS..(r + 1) * CARD_DRAW_COLS];
            for (k, &h) in self.horizons.iter().enumerate() {
                x[k] = if h >= n {
                    DRAW_P_UNIT
                } else if at_pos {
                    if pos < h { DRAW_P_UNIT } else { 0 }
                } else {
                    odds[k].get(count)
                };
            }
        }
        let [lo, hi] = self.sample(pile);
        let x = &mut *obs.next_hand;
        debug_assert_eq!(x.len(), NEXT_HAND);
        x[nh::NEXT_DRAW] = self.draw.min(i16::MAX as u32) as i16;
        let cols = [
            (nh::NEXT_BLOCK_MIN, nh::NEXT_BLOCK_MAX),
            (nh::NEXT_ATTACK_MIN, nh::NEXT_ATTACK_MAX),
            (nh::NEXT_BLOCK_E_MIN, nh::NEXT_BLOCK_E_MAX),
            (nh::NEXT_ATTACK_E_MIN, nh::NEXT_ATTACK_E_MAX),
        ];
        for (k, (cmin, cmax)) in cols.into_iter().enumerate() {
            x[cmin] = super::encode::sat16(lo[k]);
            x[cmax] = super::encode::sat16(hi[k]);
        }
    }

    /// The min and max of [`totals`] over [`SAMPLES`] hands (module docs).
    fn sample(&mut self, pile: usize) -> [[i32; 4]; 2] {
        // A canonical order for the pool (the hand's discards came in hand order); built only when
        // a hand can reach it.
        if self.short {
            self.pool.sort_unstable();
        }
        let energy = self.energy.clamp(0, MAX_ENERGY as i32) as usize;
        let mut rng = SplitMix(SAMPLER_SEED);
        let mut lo = [i32::MAX; 4];
        let mut hi = [i32::MIN; 4];
        let mut hand = [SimCard::default(); HAND_LIMIT];
        for _ in 0..SAMPLES {
            hand[..self.kept_n].copy_from_slice(&self.kept[..self.kept_n]);
            let mut len = self.kept_n;
            let (mut j, mut k) = (0usize, 0usize);
            for i in 0..self.draw as usize {
                if len >= HAND_LIMIT {
                    break;
                }
                let c = if i < pile {
                    match self.known.get(i).copied().flatten() {
                        Some(c) => c,
                        None => {
                            let m = self.unknown.len();
                            if j >= m {
                                break;
                            }
                            let r = j + rng.below((m - j) as u64) as usize;
                            self.unknown.swap(j, r);
                            j += 1;
                            self.unknown[j - 1]
                        }
                    }
                } else {
                    let m = self.pool.len();
                    if k >= m {
                        break;
                    }
                    let r = k + rng.below((m - k) as u64) as usize;
                    self.pool.swap(k, r);
                    k += 1;
                    self.pool[k - 1]
                };
                hand[len] = c;
                len += 1;
            }
            let t = totals(&hand[..len], energy);
            for q in 0..4 {
                lo[q] = lo[q].min(t[q]);
                hi[q] = hi[q].max(t[q]);
            }
            // Every hand draws the same counts from each source (they depend on D, the pile's size
            // and its public positions alone); a source drawn whole (or not at all) gives every hand
            // the same multiset, so the other hands would repeat this one's totals.
            if (j == 0 || j == self.unknown.len()) && (k == 0 || k == self.pool.len()) {
                break;
            }
        }
        [lo, hi]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffers::ObsStore;
    use crate::schema::cd;

    fn code(id: CardId) -> i16 {
        id.index() as i16 + 1
    }

    fn card(id: CardId, cost: i16, dmg: i16, blk: i16) -> CardRow {
        let mut a = [0i16; CARD_COLS];
        a[cc::CARD_ID] = code(id);
        a[cc::COST] = cost;
        a[cc::COST_FOR_TURN] = cost;
        a[cc::BASE_DAMAGE] = dmg;
        a[cc::DAMAGE] = dmg;
        a[cc::BASE_BLOCK] = blk;
        a[cc::BLOCK] = blk;
        a[cc::MAGIC] = -1;
        CardRow {
            a,
            b: [0u8; CARD_B_COLS],
        }
    }

    fn strike() -> CardRow {
        card(CardId::StrikeR, 1, 6, -1)
    }

    fn defend() -> CardRow {
        card(CardId::DefendR, 1, -1, 5)
    }

    /// A draw-pile group row at table row `row`.
    fn put_group(o: &mut ObsStore, row: usize, r: &CardRow, count: i16) {
        let mut b = o.block();
        let x = b.row(0);
        let a = &mut x.cards[row * CARD_COLS..(row + 1) * CARD_COLS];
        a.copy_from_slice(&r.a);
        a[cc::LOC] = Loc::Draw as i16;
        a[cc::POS] = -1;
        a[cc::COUNT] = count;
    }

    fn put_known(o: &mut ObsStore, row: usize, r: &CardRow, pos: i16) {
        let mut b = o.block();
        let x = b.row(0);
        let a = &mut x.cards[row * CARD_COLS..(row + 1) * CARD_COLS];
        a.copy_from_slice(&r.a);
        a[cc::LOC] = Loc::Draw as i16;
        a[cc::POS] = pos;
        a[cc::COUNT] = 1;
        x.cards_b[row * CARD_B_COLS + cb::POS_KNOWN] = 1;
    }

    fn odds(o: &ObsStore, row: usize) -> [i16; 3] {
        let x = &o.cards_draw[row * CARD_DRAW_COLS..(row + 1) * CARD_DRAW_COLS];
        [x[cd::P_DRAW_D], x[cd::P_DRAW_D3], x[cd::P_DRAW_2D]]
    }

    fn write(s: &mut DrawScratch, o: &mut ObsStore, pile: usize) {
        let mut b = o.block();
        let mut x = b.row(0);
        s.write(&mut x, pile, 0..CARD_ROWS);
    }

    /// The exact hypergeometric by binomials, in float64.
    fn hyper(n: u64, c: u64, h: u64) -> f64 {
        fn binom(n: u64, k: u64) -> f64 {
            if k > n {
                return 0.0;
            }
            (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
        }
        1.0 - binom(n - c, h) / binom(n, h)
    }

    #[test]
    fn a_two_card_pile_is_drawn_whole() {
        let mut s = DrawScratch::new();
        s.begin(5, 3, 2);
        let keys = [defend(), strike()];
        s.unknown_from(&keys);
        let mut o = ObsStore::new(1);
        put_group(&mut o, 10, &defend(), 1);
        put_group(&mut o, 11, &strike(), 1);
        write(&mut s, &mut o, 2);
        assert_eq!(odds(&o, 10), [10000; 3]);
        assert_eq!(odds(&o, 11), [10000; 3]);
        // Other rows stay zero.
        assert_eq!(odds(&o, 12), [0; 3]);
        assert_eq!(odds(&o, 0), [0; 3]);
    }

    #[test]
    fn one_copy_in_twenty_is_the_hypergeometric() {
        let mut s = DrawScratch::new();
        s.begin(5, 3, 20);
        let mut keys = vec![strike(); 19];
        keys.push(card(CardId::Bash, 2, 8, -1));
        keys.sort();
        s.unknown_from(&keys);
        let mut o = ObsStore::new(1);
        put_group(&mut o, 10, &card(CardId::Bash, 2, 8, -1), 1);
        put_group(&mut o, 11, &strike(), 19);
        write(&mut s, &mut o, 20);
        // D 5: one copy among 20 is in the first 5 with probability 5/20.
        assert_eq!(odds(&o, 10)[0], (10000.0f64 * 5.0 / 20.0).round() as i16);
        assert_eq!(odds(&o, 10)[1], unit(hyper(20, 1, 8)));
        assert_eq!(odds(&o, 10)[2], unit(hyper(20, 1, 10)));
        assert_eq!(odds(&o, 10), [2500, 4000, 5000]);
        // 19 Strikes in 20: one in the first 5 for sure.
        assert_eq!(odds(&o, 11), [10000; 3]);
    }

    #[test]
    fn a_count_two_group() {
        let mut s = DrawScratch::new();
        s.begin(5, 3, 12);
        let mut keys = vec![strike(); 2];
        keys.extend(vec![defend(); 10]);
        keys.sort();
        s.unknown_from(&keys);
        let mut o = ObsStore::new(1);
        put_group(&mut o, 10, &strike(), 2);
        put_group(&mut o, 11, &defend(), 10);
        write(&mut s, &mut o, 12);
        // 1 - C(10, 5) / C(12, 5) = 1 - 252 / 792; 1 - C(10, 8) / C(12, 8) = 1 - 45 / 495;
        // 1 - C(10, 10) / C(12, 10) = 1 - 1 / 66.
        assert_eq!(odds(&o, 10)[0], unit(1.0 - 252.0 / 792.0));
        assert_eq!(odds(&o, 10)[1], unit(1.0 - 45.0 / 495.0));
        assert_eq!(odds(&o, 10)[2], unit(1.0 - 1.0 / 66.0));
        assert_eq!(odds(&o, 10), [6818, 9091, 9848]);
        for (c, h) in [(2, 5), (2, 8), (2, 10), (10, 5), (10, 8), (10, 10)] {
            assert!((p_any(12, c, h) - hyper(12, c as u64, h as u64)).abs() < 1e-12);
        }
        assert_eq!(odds(&o, 11), [10000; 3]);
    }

    #[test]
    fn every_position_known_reads_zero_or_one() {
        // Frozen Eye: every draw-pile card is a known row; nothing is grouped.
        let mut s = DrawScratch::new();
        s.begin(5, 3, 12);
        let mut o = ObsStore::new(1);
        for pos in 0..12u32 {
            let r = if pos % 2 == 0 { strike() } else { defend() };
            s.known(&r, pos);
            put_known(&mut o, 10 + pos as usize, &r, pos as i16);
        }
        s.unknown_from(&[]);
        write(&mut s, &mut o, 12);
        for pos in 0..12u32 {
            let want = [5u32, 8, 10].map(|h| if pos < h { 10000 } else { 0 });
            assert_eq!(odds(&o, 10 + pos as usize), want, "pos {pos}");
        }
        // The sampled hands are all the top five: 3 Strikes, 2 Defends.
        let x = &o.next_hand;
        assert_eq!(x[nh::NEXT_DRAW], 5);
        assert_eq!((x[nh::NEXT_BLOCK_MIN], x[nh::NEXT_BLOCK_MAX]), (10, 10));
        assert_eq!((x[nh::NEXT_ATTACK_MIN], x[nh::NEXT_ATTACK_MAX]), (18, 18));
        // Three energy: the best block plays both Defends, the best attack three Strikes.
        assert_eq!((x[nh::NEXT_BLOCK_E_MIN], x[nh::NEXT_BLOCK_E_MAX]), (10, 10));
        assert_eq!(
            (x[nh::NEXT_ATTACK_E_MIN], x[nh::NEXT_ATTACK_E_MAX]),
            (18, 18)
        );
    }

    #[test]
    fn a_known_top_card_and_the_grouped_rest() {
        // A card put on top (pos 0) over 9 unknown cards: the top card is drawn for sure, and the
        // rest's horizon and size both shrink by one.
        let mut s = DrawScratch::new();
        s.begin(5, 3, 10);
        let bash = card(CardId::Bash, 2, 8, -1);
        s.known(&bash, 0);
        let mut keys = vec![strike(); 8];
        keys.push(defend());
        keys.sort();
        s.unknown_from(&keys);
        let mut o = ObsStore::new(1);
        put_known(&mut o, 10, &bash, 0);
        put_group(&mut o, 11, &defend(), 1);
        put_group(&mut o, 12, &strike(), 8);
        write(&mut s, &mut o, 10);
        assert_eq!(odds(&o, 10), [10000; 3]);
        // The Defend: one of 9 unknown cards, 4, 7 and 9 unknown slots in the horizons.
        assert_eq!(odds(&o, 11), [unit(4.0 / 9.0), unit(7.0 / 9.0), 10000]);
        // A known card below the horizon takes none of its slots.
        let mut s = DrawScratch::new();
        s.begin(5, 3, 10);
        s.known(&bash, 9); // the bottom of a 10-card pile
        s.unknown_from(&keys);
        let mut o = ObsStore::new(1);
        put_known(&mut o, 10, &bash, 9);
        put_group(&mut o, 11, &defend(), 1);
        write(&mut s, &mut o, 10);
        assert_eq!(odds(&o, 10), [0, 0, 10000]);
        assert_eq!(odds(&o, 11), [unit(5.0 / 9.0), unit(8.0 / 9.0), 10000]);
    }

    #[test]
    fn the_sampler_is_a_function_of_the_multiset() {
        // Two encodes of one multiset (the encoder passes the sorted keys), through fresh and reused
        // scratches, give the same bytes.
        let mut keys = vec![strike(); 5];
        keys.extend(vec![defend(); 4]);
        keys.push(card(CardId::Bash, 2, 8, -1));
        keys.push(card(CardId::Whirlwind, -1, 5, -1));
        keys.sort();
        let run = |keys: &[CardRow]| {
            let mut s = DrawScratch::new();
            s.begin(5, 3, keys.len());
            s.unknown_from(keys);
            s.discard_from(&[strike(), defend()]);
            let mut o = ObsStore::new(1);
            write(&mut s, &mut o, keys.len());
            let first = o.next_hand.clone();
            // The same scratch again (the arrays as the last observation left them).
            s.begin(5, 3, keys.len());
            s.unknown_from(keys);
            s.discard_from(&[strike(), defend()]);
            write(&mut s, &mut o, keys.len());
            assert_eq!(first, o.next_hand);
            first
        };
        let a = run(&keys);
        assert_eq!(a, run(&keys));
        // The sampled hands vary: 5 Strikes and 4 Defends in 11 cards.
        assert!(a[nh::NEXT_BLOCK_MIN] < a[nh::NEXT_BLOCK_MAX], "{a:?}");
        assert!(a[nh::NEXT_ATTACK_MIN] < a[nh::NEXT_ATTACK_MAX], "{a:?}");
    }

    #[test]
    fn retained_cards_and_runic_pyramid() {
        // A retained card stays; under Runic Pyramid every card but an ethereal one stays.
        let mut keys = vec![strike(); 10];
        keys.sort();
        let mut retained = defend();
        retained.b[cb::RETAIN] = 1;
        let mut ethereal = card(CardId::GhostlyArmor, 1, -1, 10);
        ethereal.b[cb::ETHEREAL] = 1;
        let run = |pyramid: bool| {
            let mut s = DrawScratch::new();
            s.begin(5, 3, keys.len());
            s.hand(&retained, pyramid);
            s.hand(&defend(), pyramid);
            s.hand(&ethereal, pyramid);
            s.unknown_from(&keys);
            let mut o = ObsStore::new(1);
            write(&mut s, &mut o, keys.len());
            o.next_hand.clone()
        };
        // Without the relic: the retained Defend (5) and five Strikes.
        let x = run(false);
        assert_eq!((x[nh::NEXT_BLOCK_MIN], x[nh::NEXT_BLOCK_MAX]), (5, 5));
        assert_eq!((x[nh::NEXT_ATTACK_MIN], x[nh::NEXT_ATTACK_MAX]), (30, 30));
        assert_eq!((x[nh::NEXT_BLOCK_E_MIN], x[nh::NEXT_ATTACK_E_MIN]), (5, 18));
        // Runic Pyramid: both Defends stay, the Ghostly Armor exhausts.
        let x = run(true);
        assert_eq!((x[nh::NEXT_BLOCK_MIN], x[nh::NEXT_BLOCK_MAX]), (10, 10));
        assert_eq!((x[nh::NEXT_ATTACK_MIN], x[nh::NEXT_ATTACK_MAX]), (30, 30));
    }

    #[test]
    fn a_short_pile_reshuffles_the_discard_and_the_hand() {
        // Two Strikes in the draw pile, D 5: both come, then three of the reshuffle pool (three
        // Defends in the discard pile and the hand's Bash, which the turn's end discards).
        let mut s = DrawScratch::new();
        s.begin(5, 3, 2);
        let bash = card(CardId::Bash, 2, 8, -1);
        s.hand(&bash, false);
        s.unknown_from(&[strike(), strike()]);
        s.discard_from(&[defend(), defend(), defend()]);
        let mut o = ObsStore::new(1);
        put_group(&mut o, 10, &strike(), 2);
        write(&mut s, &mut o, 2);
        assert_eq!(odds(&o, 10), [10000; 3]);
        let x = &o.next_hand;
        // Every hand: 2 Strikes (12) and three of {Defend x3, Bash}: block 10 or 15, attack 12 or 20.
        assert_eq!((x[nh::NEXT_BLOCK_MIN], x[nh::NEXT_BLOCK_MAX]), (10, 15));
        assert_eq!((x[nh::NEXT_ATTACK_MIN], x[nh::NEXT_ATTACK_MAX]), (12, 20));
        // An empty pool: the hand is the two Strikes.
        let mut s = DrawScratch::new();
        s.begin(5, 3, 2);
        s.unknown_from(&[strike(), strike()]);
        let mut o = ObsStore::new(1);
        write(&mut s, &mut o, 2);
        assert_eq!(o.next_hand[nh::NEXT_ATTACK_MAX], 12);
        assert_eq!(o.next_hand[nh::NEXT_BLOCK_MAX], 0);
    }

    #[test]
    fn the_hand_stops_at_ten() {
        // Nine retained Defends and D 5: one draw.
        let mut s = DrawScratch::new();
        s.begin(5, 3, 10);
        let mut retained = defend();
        retained.b[cb::RETAIN] = 1;
        for _ in 0..9 {
            s.hand(&retained, false);
        }
        s.unknown_from(&vec![strike(); 10]);
        let mut o = ObsStore::new(1);
        write(&mut s, &mut o, 10);
        let x = &o.next_hand;
        assert_eq!((x[nh::NEXT_BLOCK_MIN], x[nh::NEXT_ATTACK_MIN]), (45, 6));
        assert_eq!((x[nh::NEXT_BLOCK_MAX], x[nh::NEXT_ATTACK_MAX]), (45, 6));
    }

    #[test]
    fn the_knapsack_by_hand() {
        let c = |cost, block, attack| SimCard {
            cost,
            block,
            attack,
        };
        // Energy 3: Bludgeon (3, 32) alone beats Strike + Strike + Pommel (1+1+1: 6+6+9 = 21).
        let hand = [c(3, 0, 32), c(1, 0, 6), c(1, 0, 6), c(1, 0, 9), c(1, 5, 0)];
        assert_eq!(totals(&hand, 3), [5, 53, 5, 32]);
        // Energy 4: Bludgeon + Pommel.
        assert_eq!(totals(&hand, 4), [5, 53, 5, 41]);
        // A 0-cost card always fits; an unplayable one never counts in the knapsack; one costing
        // more than the energy neither.
        let hand = [
            c(0, 0, 3),
            c(-2, 0, 0),
            c(2, 12, 0),
            c(5, 30, 0),
            c(1, 8, 0),
        ];
        assert_eq!(totals(&hand, 3), [50, 3, 20, 3]);
        // An X-cost card costs all the energy (its values already times it).
        let hand = [c(-1, 0, 15), c(1, 0, 6), c(1, 0, 6)];
        assert_eq!(totals(&hand, 3), [0, 27, 0, 15]);
        assert_eq!(totals(&hand, 0), [0, 27, 0, 15]);
        // Iron Wave counts in both knapsacks.
        let hand = [c(1, 5, 5), c(2, 0, 14), c(1, 8, 0)];
        assert_eq!(totals(&hand, 2), [13, 19, 13, 14]);
    }

    #[test]
    fn card_values() {
        // Twin Strike hits twice, Pummel and Sword Boomerang their magic number; Whirlwind at
        // `energy_master`.
        let mut twin = card(CardId::TwinStrike, 1, 5, -1);
        twin.a[cc::MAGIC] = 2;
        assert_eq!(sim_card(&twin, 3).attack, 10);
        let mut pummel = card(CardId::Pummel, 1, 2, -1);
        pummel.a[cc::MAGIC] = 4;
        assert_eq!(sim_card(&pummel, 3).attack, 8);
        let mut boomerang = card(CardId::SwordBoomerang, 1, 3, -1);
        boomerang.a[cc::MAGIC] = 3;
        assert_eq!(sim_card(&boomerang, 3).attack, 9);
        let ww = card(CardId::Whirlwind, -1, 5, -1);
        assert_eq!(
            sim_card(&ww, 4),
            SimCard {
                cost: -1,
                block: 0,
                attack: 20
            }
        );
        let wave = card(CardId::IronWave, 1, 5, 5);
        assert_eq!(
            sim_card(&wave, 3),
            SimCard {
                cost: 1,
                block: 5,
                attack: 5
            }
        );
        // Java's -1 "no value" columns count as nothing.
        assert_eq!(sim_card(&card(CardId::Inflame, 1, -1, -1), 3).attack, 0);
    }

    /// Every class's multi-hit cards as the encoding types them (`spec_data.CARD_EFFECTS`'
    /// `hits`: a constant, or `M` the magic number), the engine's `use` queueing that many damage
    /// actions; the hits a combat's state decides count 1, as every other card; the Ironclad's
    /// three as before.
    #[test]
    fn every_classes_multi_hit_cards() {
        let magic = 4;
        let hits = |id: CardId| hit_count(code(id), magic);
        for (id, n) in [
            (CardId::TwinStrike, 2),
            (CardId::DaggerSpray, 2),
            (CardId::GlassKnife, 2),
            (CardId::FlyingSleeves, 2),
            (CardId::Eviscerate, 3),
            (CardId::RiddleWithHoles, 5),
        ] {
            assert_eq!(hits(id), n, "{id:?}");
        }
        for id in [
            CardId::Pummel,
            CardId::SwordBoomerang,
            CardId::RipAndTear,
            CardId::Ragnarok,
            CardId::Tantrum,
            CardId::Expunger,
        ] {
            assert_eq!(hits(id), magic as i32, "{id:?}");
            assert_eq!(hit_count(code(id), -1), 0, "{id:?}");
        }
        for id in [
            CardId::ThunderStrike,
            CardId::Barrage,
            CardId::Finisher,
            CardId::Flechettes,
            CardId::BowlingBash,
            CardId::Bane,
            CardId::Shiv,
            CardId::StrikeR,
            CardId::Whirlwind,
            CardId::Skewer,
        ] {
            assert_eq!(hits(id), 1, "{id:?}");
        }
        assert_eq!(hit_count(0, magic), 1);
        // Riddle with Holes at 3 damage, an Expunger of X 3 at 9.
        assert_eq!(
            sim_card(&card(CardId::RiddleWithHoles, 2, 3, -1), 3).attack,
            15
        );
        let mut blade = card(CardId::Expunger, 1, 9, -1);
        blade.a[cc::MAGIC] = 3;
        assert_eq!(sim_card(&blade, 3).attack, 27);
    }

    #[test]
    fn the_odds_table_is_p_any() {
        // Every (n, u) and count, in any order of the asks, against the closed form's float64.
        for n in 0..40u32 {
            for u in 0..=n + 2 {
                let mut t = OddsTable::new(n, u);
                for c in (0..=n.min(40)).rev().chain(0..=n.min(40)) {
                    assert_eq!(t.get(c), unit(p_any(n, c, u)), "{n} {c} {u}");
                }
            }
        }
    }

    #[test]
    fn p_any_edges() {
        assert_eq!(p_any(10, 0, 5), 0.0);
        assert_eq!(p_any(10, 3, 0), 0.0);
        assert_eq!(p_any(10, 3, 10), 1.0);
        assert_eq!(p_any(10, 6, 5), 1.0); // more copies than the slots left out
        assert_eq!(p_any(0, 0, 0), 0.0);
        for n in 1..30u32 {
            for c in 0..=n {
                for u in 0..=n {
                    let want = if c == 0 || u == 0 {
                        0.0
                    } else {
                        hyper(n as u64, c as u64, u as u64)
                    };
                    assert!((p_any(n, c, u) - want).abs() < 1e-9, "{n} {c} {u}");
                }
            }
        }
    }
}
