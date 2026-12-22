//! The row's derived tables (schema 1.23): `counts` and `hashes`, written after every other
//! table of an observation row, the mask included ([`crate::slot::EnvSlot::encode`]), as
//! functions of those tables' bytes alone. They carry nothing the row does not already show (no
//! game state, no hidden information): what the trainer's jagged runner computed on the device
//! before every leaf pass (`python/sts_train/encoding/graphs.py`: the per-type token counts, the
//! per-option block's count bounds, the row hash behind the identical-row groups), so the host
//! reads a pass's sizes and groups from the block it already holds, with no set-up kernels and
//! no host sync (`--search-sizes env`; docs/research/2026-10-17-graph-keys.md §4).
//!
//! **`counts`** ([`crate::schema::cn`]): the featurizer's `exists` rules per variable token
//! type, and the cross-attention block's per-row upper bounds (`xattn.counts`), spelled out at
//! the columns. **`hashes`** ([`crate::schema::hs`]): per hashed observation table
//! ([`crate::schema::HASHED_TABLES`], in canonical order) the 64-bit [`table_hash`] of the row's
//! bytes in it.
//!
//! **The hash** ([`table_hash`]; `python/sts_train/encoding/envsizes.py` reimplements it in
//! numpy and a test checks rows against the env): the table's bytes (little-endian, as the ring
//! stores them) in 32-byte chunks, each chunk four 8-byte words, one per lane; a lane `l` of
//! table `t` starts at `finalize(K1 * (4 t + l + 1))` and folds its word by `h = (h ^ w) * K2;
//! h ^= h >> 29` (wrapping); the last chunk is zero-padded to 32 bytes; the lanes are folded
//! into lane 0 by the same step, the byte count is xored in and splitmix64's finalizer
//! ([`finalize`]) ends it. Four lanes keep four multiplies in flight (the step's latency, not
//! its throughput, bounds one lane). The cost is a pass over the row's ~10 KB: measured with
//! `sts-poolbench` (the `leaf` part prints `derive`).
//!
//! Neither table changes the engine or the env's decisions: the determinism change at schema
//! 1.23 is the rows' new bytes alone.

use crate::buffers::ObsRow;
use crate::layout::{ACTION_COUNT, CARD_ROWS, MAX_MONSTERS, MAX_POTIONS, OPTION_ROWS};
use crate::schema::{
    ACT_DECK_COLS, ACT_DECK_ROWS, BAG_COLS, BAG_ROWS, CARD_COLS, DecisionKind, DeckChange,
    E_ROOM_SYMBOL, HASH_COLS, HASHED_TABLES, INTENT_COLS, INTENT_ROWS, Loc, MAP_COLS, MAP_ROWS,
    MONSTER_COLS, OPTION_COLS, ORB_COLS, ORB_ROWS, POTION_COLS, POWER_COLS, POWER_ROWS, RELIC_COLS,
    RELIC_ROWS, ad, bg, cc, cn, hs, ic, mc, mp, ob, oc, pc, po, rc, sc,
};

/// `E_ROOM_SYMBOL`'s BOSS code (`scalars.room_kind` in a boss room).
const ROOM_BOSS: i32 = 7;
const fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
const _: () = assert!(same_bytes(
    E_ROOM_SYMBOL.values[ROOM_BOSS as usize].as_bytes(),
    b"BOSS"
));

/// The hash's constants: the golden ratio (the lanes' seeds), splitmix64's two multipliers.
pub const K1: u64 = 0x9E37_79B9_7F4A_7C15;
pub const K2: u64 = 0xBF58_476D_1CE4_E5B9;
pub const K3: u64 = 0x94D0_49BB_1331_11EB;
/// Lanes per chunk and bytes per chunk (one 8-byte word per lane).
pub const LANES: usize = 4;
pub const CHUNK: usize = 8 * LANES;

/// The per-option block's constants the bounds use (`python/sts_train/encoding/xattn.py`,
/// `xattn_units.py`, `gauntlet.py`): the most options a candidate row may have, the most
/// encounters of a group's base set, the deck rows applied per option, the resolved options per
/// row, the evaluator's deck slots.
pub const MAX_OPTIONS: i32 = 25;
pub const MAX_ENC: i32 = 14;
pub const MAX_STEPS: i32 = 12;
pub const MAX_RESOLVED: i32 = 2;
pub const DECK_SLOTS: i32 = 64;
/// The fixed tokens `xtok` counts beside the variable types (GLOBAL, VALUE, PLAYER).
pub const FIXED_TOKENS: i32 = 3;

/// splitmix64's finalizer.
#[inline]
pub const fn finalize(h: u64) -> u64 {
    let z = (h ^ (h >> 30)).wrapping_mul(K2);
    let z = (z ^ (z >> 27)).wrapping_mul(K3);
    z ^ (z >> 31)
}

/// One lane's step: fold the word in.
#[inline]
pub const fn mix(h: u64, w: u64) -> u64 {
    let h = (h ^ w).wrapping_mul(K2);
    h ^ (h >> 29)
}

/// Lane `lane`'s start for table `table`.
#[inline]
pub const fn lane_seed(table: usize, lane: usize) -> u64 {
    finalize(K1.wrapping_mul((table * LANES + lane) as u64 + 1))
}

/// [`lane_seed`] of every hashed table's lanes, computed at compile time ([`write_hashes`]).
const SEEDS: [[u64; LANES]; HASHED_TABLES] = {
    let mut s = [[0u64; LANES]; HASHED_TABLES];
    let mut t = 0;
    while t < HASHED_TABLES {
        let mut l = 0;
        while l < LANES {
            s[t][l] = lane_seed(t, l);
            l += 1;
        }
        t += 1;
    }
    s
};

/// A table's elements as little-endian bytes (what the ring stores and numpy reads).
pub trait Bytes: Copy {
    const SIZE: usize;
    fn put(self, out: &mut [u8]);
}

impl Bytes for i32 {
    const SIZE: usize = 4;
    #[inline]
    fn put(self, out: &mut [u8]) {
        out[..4].copy_from_slice(&self.to_le_bytes());
    }
}

impl Bytes for i16 {
    const SIZE: usize = 2;
    #[inline]
    fn put(self, out: &mut [u8]) {
        out[..2].copy_from_slice(&self.to_le_bytes());
    }
}

impl Bytes for u8 {
    const SIZE: usize = 1;
    #[inline]
    fn put(self, out: &mut [u8]) {
        out[0] = self;
    }
}

/// The hash of `bytes` as table `table`'s (module docs).
pub fn table_hash(bytes: &[u8], table: usize) -> u64 {
    let mut h = [0u64; LANES];
    for (l, x) in h.iter_mut().enumerate() {
        *x = lane_seed(table, l);
    }
    let (chunks, rem) = bytes.as_chunks::<CHUNK>();
    for c in chunks {
        fold(&mut h, c);
    }
    if !rem.is_empty() {
        let mut pad = [0u8; CHUNK];
        pad[..rem.len()].copy_from_slice(rem);
        fold(&mut h, &pad);
    }
    let mut out = h[0];
    for &x in &h[1..] {
        out = mix(out, x);
    }
    finalize(out ^ bytes.len() as u64)
}

#[inline]
fn fold(h: &mut [u64; LANES], chunk: &[u8; CHUNK]) {
    let (words, _) = chunk.as_chunks::<8>();
    for (x, w) in h.iter_mut().zip(words) {
        *x = mix(*x, u64::from_le_bytes(*w));
    }
}

/// [`table_hash`] of a typed table row: its elements' little-endian bytes, chunk by chunk,
/// without materializing the row (the same value as `table_hash` of the bytes).
pub fn row_hash<T: Bytes>(elems: &[T], table: usize) -> u64 {
    let mut h = [0u64; LANES];
    for (l, x) in h.iter_mut().enumerate() {
        *x = lane_seed(table, l);
    }
    let per = CHUNK / T::SIZE;
    let mut buf = [0u8; CHUNK];
    let mut chunks = elems.chunks_exact(per);
    for c in &mut chunks {
        for (k, e) in c.iter().enumerate() {
            e.put(&mut buf[k * T::SIZE..]);
        }
        fold(&mut h, &buf);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        buf = [0u8; CHUNK];
        for (k, e) in rem.iter().enumerate() {
            e.put(&mut buf[k * T::SIZE..]);
        }
        fold(&mut h, &buf);
    }
    let mut out = h[0];
    for &x in &h[1..] {
        out = mix(out, x);
    }
    finalize(out ^ (elems.len() * T::SIZE) as u64)
}

/// Saturating conversion into the `counts` table.
#[inline]
fn c16(x: i32) -> i16 {
    x.clamp(0, i16::MAX as i32) as i16
}

/// Writes `obs.counts` and `obs.hashes` from the row's other tables as they stand (the mask
/// included): the last step of writing a row. Idempotent; never reads the two tables it writes.
pub fn write(obs: &mut ObsRow<'_>) {
    if obs.hashes.is_empty() {
        return;
    }
    let mut lap = crate::prof::Lap::start();
    write_counts(obs);
    lap.mark(crate::prof::Sec::Counts);
    write_hashes(obs);
    lap.mark(crate::prof::Sec::Hashes);
}

/// The rows of table `t` (`rows` rows of `C` columns) whose column `col` is not 0.
#[inline(always)]
fn rows_with<const C: usize, T: Copy + Default + PartialEq>(
    t: &[T],
    rows: usize,
    col: usize,
) -> i32 {
    let (rows, _) = t[..rows * C].as_chunks::<C>();
    rows.iter().filter(|r| r[col] != T::default()).count() as i32
}

/// `counts` alone (the token counts and the block's bounds; `cn`).
pub fn write_counts(obs: &mut ObsRow<'_>) {
    let mut n = [0i32; crate::schema::COUNTS];
    // The token types (`Featurizer.exists`).
    n[cn::MONSTER] = rows_with::<MONSTER_COLS, _>(obs.monsters, MAX_MONSTERS, mc::MONSTER_ID);
    n[cn::CARD] = rows_with::<CARD_COLS, _>(obs.cards, CARD_ROWS, cc::CARD_ID);
    n[cn::POWER] = rows_with::<POWER_COLS, _>(obs.powers, POWER_ROWS, pc::POWER_ID);
    let n_rel = rows_with::<RELIC_COLS, _>(obs.relics, RELIC_ROWS, rc::RELIC_ID);
    n[cn::RELIC] = n_rel;
    n[cn::POTION] = rows_with::<POTION_COLS, _>(obs.potions, MAX_POTIONS, po::SLOT_EXISTS);
    n[cn::OPTION] = rows_with::<OPTION_COLS, _>(obs.options, OPTION_ROWS, oc::KIND);
    let nodes = rows_with::<MAP_COLS, _>(obs.map, MAP_ROWS, mp::SYMBOL);
    n[cn::ROOM] = (nodes > 0) as i32;
    n[cn::MAPNODE] = nodes;
    n[cn::MAPNODE_MAP] = if obs.scalars[sc::DECISION_KIND] == DecisionKind::Map as i32 {
        nodes
    } else {
        0
    };
    let n_legal = obs.mask.iter().filter(|&&b| b != 0).count() as i32;
    n[cn::ACTION] = n_legal;
    // Schema 2.0: the orb slots (the empty ones included; zero out of combat).
    n[cn::ORB] = rows_with::<ORB_COLS, _>(obs.orbs, ORB_ROWS, ob::ORB_ID);
    // Schema 2.1: the monsters' intent rows (zero out of combat, so `xtok` leaves them out).
    n[cn::INTENT] = rows_with::<INTENT_COLS, _>(obs.intents, INTENT_ROWS, ic::MOVE_ID);

    // The block's bounds (`xattn.candidates`): the act-deck rows of legal actions.
    let ooc = obs.scalars[sc::TURN] == 0;
    let (mut n_opt, mut any_change, mut n_def, mut n_fight) = (0i32, false, 0i32, 0i32);
    let (mut ins_max, mut radd_max, mut ins, mut radd) = (0i32, 0i32, 0i32, 0i32);
    let mut prev_slot = -1i32;
    for r in 0..ACT_DECK_ROWS {
        let t = &obs.act_deck[r * ACT_DECK_COLS..(r + 1) * ACT_DECK_COLS];
        let slot = t[ad::SLOT] as i32;
        let legal = slot > 0 && slot < ACTION_COUNT as i32 && obs.mask[slot as usize] != 0;
        if legal {
            let change = t[ad::CHANGE];
            if slot != prev_slot {
                // An option's first row: close the previous option's step counts.
                ins_max = ins_max.max(ins);
                radd_max = radd_max.max(radd);
                ins = 0;
                radd = 0;
                n_opt += 1;
            }
            any_change |= change != DeckChange::None as i16;
            if change == DeckChange::DeferredRemove as i16
                || change == DeckChange::DeferredUpgrade as i16
                || change == DeckChange::DeferredDuplicate as i16
            {
                n_def += 1;
            }
            if change == DeckChange::Fight as i16 && t[ad::ENC_ID] > 0 {
                n_fight += 1;
            }
            if change == DeckChange::AddCard as i16 || change == DeckChange::DuplicateCard as i16 {
                ins += 1;
            }
            if change == DeckChange::AddRelic as i16 {
                radd += 1;
            }
        }
        prev_slot = slot;
    }
    ins_max = ins_max.max(ins).min(MAX_STEPS);
    radd_max = radd_max.max(radd).min(MAX_STEPS);
    let cand = ooc && any_change && n_opt <= MAX_OPTIONS;
    if cand {
        let (mut n_deck, mut deck_cards) = (0i32, 0i32);
        for r in 0..CARD_ROWS {
            let c = &obs.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
            if c[cc::LOC] == Loc::Deck as i16 && c[cc::CARD_ID] > 0 {
                n_deck += 1;
                deck_cards += (c[cc::COUNT] as i32).max(0);
            }
        }
        let deck_cards = deck_cards.min(DECK_SLOTS);
        let n_res = n_def.min(MAX_RESOLVED);
        let n_base = n_legal - n_opt;
        n[cn::XROWS] = 1;
        n[cn::XOPT] = n_opt;
        n[cn::XBASE] = n_base;
        n[cn::XUNIT] = 1 + n_opt + n_res * n_deck;
        n[cn::XFIGHT] = n_fight;
        let live = live_encounters(obs);
        n[cn::XENC] = live;
        n[cn::XY] = (n_opt + n_base) * live.min(MAX_ENC) + n_fight;
        n[cn::XTOK] = n[cn::MONSTER]
            + n[cn::CARD]
            + n[cn::POWER]
            + n[cn::RELIC]
            + n[cn::POTION]
            + n[cn::OPTION]
            + n[cn::ROOM]
            + n[cn::ACTION]
            + n[cn::ORB]
            + FIXED_TOKENS;
        n[cn::XWCARD] = deck_cards + ins_max + (n_res > 0) as i32;
        n[cn::XWRELIC] = n_rel + radd_max;
    }
    for (k, x) in n.iter().enumerate() {
        obs.counts[k] = c16(*x);
    }
}

/// The row's live base encounters by the block's rule (`xattn_units._encounter_candidates`,
/// `live_encounters`; the `xenc` column): the `bags` rows of the next monster and the next elite
/// with an id and a chance (each row, duplicates included), the shown boss (`act_boss_id`) while
/// it is ahead (behind: out of combat on or past its act's boss floor, 16/33/50, or in a boss
/// room), and at A20 in Act 3 before the second boss's room (floor 51), when the shown boss is
/// one of the three Act 3 bosses, the other two at a half chance each.
pub fn live_encounters(obs: &ObsRow<'_>) -> i32 {
    use sts_engine::generated::ids::EncounterId;
    use sts_engine::next_rooms::{BAG_NEXT_ELITE, BAG_NEXT_MONSTER};
    let mut live = 0i32;
    for r in 0..BAG_ROWS {
        let x = &obs.bags[r * BAG_COLS..(r + 1) * BAG_COLS];
        let bag = x[bg::BAG];
        if (bag == BAG_NEXT_MONSTER as i16 || bag == BAG_NEXT_ELITE as i16)
            && x[bg::P] > 0
            && x[bg::ID] > 0
        {
            live += 1;
        }
    }
    let s = &*obs.scalars;
    let (boss, act, asc, floor) = (
        s[sc::ACT_BOSS_ID],
        s[sc::ACT],
        s[sc::ASCENSION],
        s[sc::FLOOR],
    );
    let boss_floor = match act {
        1 => 16,
        2 => 33,
        3 => 50,
        _ => 0,
    };
    let ooc = s[sc::TURN] == 0;
    let room_boss = s[sc::ROOM_KIND] == ROOM_BOSS;
    let beaten = ooc && ((boss_floor > 0 && floor >= boss_floor) || room_boss);
    if boss > 0 && !beaten {
        live += 1;
    }
    let trio = [
        EncounterId::AwakenedOne,
        EncounterId::TimeEater,
        EncounterId::DonuAndDeca,
    ];
    let in_trio = trio.iter().any(|e| e.index() as i32 + 1 == boss);
    if act == 3 && asc >= 20 && in_trio && floor <= 50 {
        live += 2;
    }
    live
}

/// A hashed table as [`row_hash`] reads it: its full 32-byte chunks, each four little-endian
/// words (one per lane) read from the elements directly, then its last, partial chunk's words
/// (the bytes zero-padded).
trait Chunks {
    /// The table's bytes.
    fn bytes(&self) -> usize;
    /// Its full chunks.
    fn full(&self) -> usize;
    /// Full chunk `k`'s words (`k < full()`).
    fn words(&self, k: usize) -> [u64; LANES];
    /// The partial chunk's words, if the bytes do not end on a chunk.
    fn tail(&self) -> Option<[u64; LANES]>;
}

/// The words of a table's last, partial chunk: its elements' bytes zero-padded to [`CHUNK`]
/// ([`row_hash`]'s remainder).
fn tail_words<T: Bytes>(rem: &[T]) -> Option<[u64; LANES]> {
    if rem.is_empty() {
        return None;
    }
    let mut buf = [0u8; CHUNK];
    for (k, e) in rem.iter().enumerate() {
        e.put(&mut buf[k * T::SIZE..]);
    }
    let (words, _) = buf.as_chunks::<8>();
    Some(std::array::from_fn(|j| u64::from_le_bytes(words[j])))
}

impl Chunks for &[i32] {
    fn bytes(&self) -> usize {
        self.len() * 4
    }
    fn full(&self) -> usize {
        self.len() / (CHUNK / 4)
    }
    #[inline(always)]
    fn words(&self, k: usize) -> [u64; LANES] {
        let c = &self.as_chunks::<{ CHUNK / 4 }>().0[k];
        std::array::from_fn(|j| u64::from(c[2 * j] as u32) | u64::from(c[2 * j + 1] as u32) << 32)
    }
    fn tail(&self) -> Option<[u64; LANES]> {
        tail_words(self.as_chunks::<{ CHUNK / 4 }>().1)
    }
}

impl Chunks for &[i16] {
    fn bytes(&self) -> usize {
        self.len() * 2
    }
    fn full(&self) -> usize {
        self.len() / (CHUNK / 2)
    }
    #[inline(always)]
    fn words(&self, k: usize) -> [u64; LANES] {
        let c = &self.as_chunks::<{ CHUNK / 2 }>().0[k];
        std::array::from_fn(|j| {
            u64::from(c[4 * j] as u16)
                | u64::from(c[4 * j + 1] as u16) << 16
                | u64::from(c[4 * j + 2] as u16) << 32
                | u64::from(c[4 * j + 3] as u16) << 48
        })
    }
    fn tail(&self) -> Option<[u64; LANES]> {
        tail_words(self.as_chunks::<{ CHUNK / 2 }>().1)
    }
}

impl Chunks for &[u8] {
    fn bytes(&self) -> usize {
        self.len()
    }
    fn full(&self) -> usize {
        self.len() / CHUNK
    }
    #[inline(always)]
    fn words(&self, k: usize) -> [u64; LANES] {
        let (words, _) = self.as_chunks::<CHUNK>().0[k].as_chunks::<8>();
        std::array::from_fn(|j| u64::from_le_bytes(words[j]))
    }
    fn tail(&self) -> Option<[u64; LANES]> {
        tail_words(self.as_chunks::<CHUNK>().1)
    }
}

/// [`row_hash`]'s end: the lanes folded into lane 0, the byte count in, the finalizer.
#[inline(always)]
fn finish(h: &[u64; LANES], bytes: usize) -> u64 {
    let mut out = h[0];
    for &x in &h[1..] {
        out = mix(out, x);
    }
    finalize(out ^ bytes as u64)
}

#[inline(always)]
fn fold_words(h: &mut [u64; LANES], w: [u64; LANES]) {
    for (x, w) in h.iter_mut().zip(w) {
        *x = mix(*x, w);
    }
}

/// A table hashed alongside others ([`write_hashes`]): its chunks fold into its own lanes in its
/// own order while each other table's chunks fold into theirs, one of its chunks beside each of
/// theirs, so the two tables' multiply chains (one per lane, each step waiting on the last) run
/// side by side. Each value is the table's own [`row_hash`].
struct Lead<A: Chunks> {
    a: A,
    /// Its next chunk and its lanes.
    k: usize,
    h: [u64; LANES],
}

impl<A: Chunks> Lead<A> {
    #[inline(always)]
    fn new(a: A, table: usize) -> Self {
        Lead {
            a,
            k: 0,
            h: SEEDS[table],
        }
    }

    /// [`row_hash`] of `b` (table `tb`), the lead's next chunks folded beside its chunks.
    #[inline(always)]
    fn beside(&mut self, b: impl Chunks, tb: usize) -> u64 {
        let mut hb = SEEDS[tb];
        let nb = b.full();
        let both = nb.min(self.a.full() - self.k);
        for j in 0..both {
            let (wa, wb) = (self.a.words(self.k + j), b.words(j));
            fold_words(&mut self.h, wa);
            fold_words(&mut hb, wb);
        }
        self.k += both;
        for j in both..nb {
            fold_words(&mut hb, b.words(j));
        }
        if let Some(w) = b.tail() {
            fold_words(&mut hb, w);
        }
        finish(&hb, b.bytes())
    }

    /// The lead's own [`row_hash`]: its chunks left, then its tail.
    #[inline(always)]
    fn finish(mut self) -> u64 {
        for k in self.k..self.a.full() {
            fold_words(&mut self.h, self.a.words(k));
        }
        if let Some(w) = self.a.tail() {
            fold_words(&mut self.h, w);
        }
        finish(&self.h, self.a.bytes())
    }
}

/// `hashes` alone (`hs`): row `i` is `OBS_TABLES[i]`'s hash for the hashed tables, the rest 0.
/// Each hash is [`row_hash`] of the table (the definition; tests check the two on random rows),
/// computed two tables at a time (`Lead`: the cards beside the smaller tables, which add up to
/// about as many chunks; the others in pairs of about the same size) from the lanes' seeds made at
/// compile time (`SEEDS`), each chunk's words read from the elements directly.
pub fn write_hashes(obs: &mut ObsRow<'_>) {
    let mut h = [0u64; HASHED_TABLES];
    // In `OBS_TABLES` order (`crate::buffers::obs_views!`).
    let o = &*obs;
    let mut cards = Lead::new(&*o.cards, 1);
    h[2] = cards.beside(&*o.cards_b, 2);
    h[7] = cards.beside(&*o.options, 7);
    h[9] = cards.beside(&*o.map, 9);
    h[10] = cards.beside(&*o.mask, 10);
    h[3] = cards.beside(&*o.hand_dmg, 3);
    h[6] = cards.beside(&*o.potions, 6);
    h[14] = cards.beside(&*o.next_hand, 14);
    h[1] = cards.finish();
    let mut powers = Lead::new(&*o.powers, 5);
    h[15] = powers.beside(&*o.act_deck, 15);
    h[5] = powers.finish();
    let mut relics = Lead::new(&*o.relics, 8);
    h[13] = relics.beside(&*o.cards_draw, 13);
    h[8] = relics.finish();
    let mut monsters = Lead::new(&*o.monsters, 4);
    h[12] = monsters.beside(&*o.bags, 12);
    h[4] = monsters.finish();
    let mut scalars = Lead::new(&*o.scalars, 0);
    h[11] = scalars.beside(&*o.paths, 11);
    h[16] = scalars.beside(&*o.orbs, 16);
    h[0] = scalars.finish();
    // Schema 2.1's table, alone (about three quarters of the cards' chunks).
    h[17] = Lead::new(&*o.intents, 17).finish();
    obs.hashes.fill(0);
    for (i, x) in h.iter().enumerate() {
        obs.hashes[i * HASH_COLS + hs::LO] = *x as u32 as i32;
        obs.hashes[i * HASH_COLS + hs::HI] = (*x >> 32) as u32 as i32;
    }
}

/// The 64-bit hash stored in `hashes` row `i` of an observation row.
pub fn stored_hash(hashes: &[i32], i: usize) -> u64 {
    let lo = hashes[i * HASH_COLS + hs::LO] as u32 as u64;
    let hi = hashes[i * HASH_COLS + hs::HI] as u32 as u64;
    hi << 32 | lo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffers::ObsStore;
    use crate::schema::{OBS_TABLES, T_COUNTS};

    #[test]
    fn the_hash_is_pinned() {
        // Fixed vectors (the numpy reimplementation pins the same: test_row_counts.py).
        assert_eq!(table_hash(&[], 0), 0xe1cf_fb13_f500_19f4);
        assert_eq!(table_hash(&[0u8; 32], 0), 0x6348_a064_c7dd_a123);
        assert_eq!(table_hash(&[0u8; 32], 1), 0x474f_8595_fd84_28df);
        assert_eq!(table_hash(&[1u8; 33], 5), 0xaf52_ae08_dbcf_02cd);
        let v: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        assert_eq!(table_hash(&v, 15), 0x3e79_08fc_dc12_7a9e);
        assert_eq!(table_hash(&[0u8; 31], 2), 0x287d_3ef2_7e62_4359);
        assert_eq!(table_hash(&[0u8; 32], 2), 0x7609_556f_0698_19d2);
    }

    #[test]
    fn a_typed_row_hashes_as_its_bytes() {
        let a: Vec<i16> = (0..301).map(|x| (x * 37 - 500) as i16).collect();
        let bytes: Vec<u8> = a.iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(row_hash(&a, 3), table_hash(&bytes, 3));
        let b: Vec<i32> = (0..70).map(|x| x * 1_000_003 - 7).collect();
        let bytes: Vec<u8> = b.iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(row_hash(&b, 0), table_hash(&bytes, 0));
        let c: Vec<u8> = (0..318).map(|x| (x % 251) as u8).collect();
        assert_eq!(row_hash(&c, 9), table_hash(&c, 9));
        // The zero padding does not alias a longer zero row: the length is folded in.
        assert_ne!(table_hash(&[0u8; 31], 2), table_hash(&[0u8; 32], 2));
        // Tables differ by seed, bytes by any bit.
        assert_ne!(table_hash(&[7u8; 64], 1), table_hash(&[7u8; 64], 2));
        let mut d = vec![0u8; 2880];
        let h0 = table_hash(&d, 1);
        d[2879] ^= 0x80;
        assert_ne!(table_hash(&d, 1), h0);
    }

    /// A splitmix64 stream for the random rows below.
    fn next(s: &mut u64) -> u64 {
        *s = s.wrapping_add(K1);
        finalize(*s)
    }

    #[test]
    fn write_hashes_is_row_hash_of_each_table() {
        let mut rng = 0x5eed_u64;
        for case in 0..200 {
            let mut store = ObsStore::new(1);
            // Random bytes, sparse rows (the encoder's: mostly zeros), all ones, all zeros.
            let fill = |x: u64| match case % 4 {
                0 => x,
                1 if x.is_multiple_of(7) => x,
                2 => u64::MAX,
                _ => 0,
            };
            for v in &mut store.scalars {
                *v = fill(next(&mut rng)) as i32;
            }
            macro_rules! fill16 {
                ($($t:ident),*) => {$(for v in &mut store.$t { *v = fill(next(&mut rng)) as i16; })*};
            }
            fill16!(
                cards, hand_dmg, monsters, powers, potions, options, relics, bags, cards_draw,
                next_hand, act_deck, orbs, intents
            );
            for v in store
                .cards_b
                .iter_mut()
                .chain(&mut store.map)
                .chain(&mut store.mask)
                .chain(&mut store.paths)
            {
                *v = fill(next(&mut rng)) as u8;
            }
            let mut block = store.block();
            let mut row = block.row(0);
            write_hashes(&mut row);
            let want = [
                row_hash(row.scalars, 0),
                row_hash(row.cards, 1),
                row_hash(row.cards_b, 2),
                row_hash(row.hand_dmg, 3),
                row_hash(row.monsters, 4),
                row_hash(row.powers, 5),
                row_hash(row.potions, 6),
                row_hash(row.options, 7),
                row_hash(row.relics, 8),
                row_hash(row.map, 9),
                row_hash(row.mask, 10),
                row_hash(row.paths, 11),
                row_hash(row.bags, 12),
                row_hash(row.cards_draw, 13),
                row_hash(row.next_hand, 14),
                row_hash(row.act_deck, 15),
                row_hash(row.orbs, 16),
                row_hash(row.intents, 17),
            ];
            assert_eq!(want.len(), HASHED_TABLES);
            for (i, &w) in want.iter().enumerate() {
                assert_eq!(stored_hash(row.hashes, i), w, "case {case} table {i}");
            }
            for i in HASHED_TABLES..crate::schema::HASH_ROWS {
                assert_eq!(stored_hash(row.hashes, i), 0);
            }
        }
    }

    /// [`Lead`] on tables of any lengths (empty ones, partial last chunks, every element type as
    /// the lead and beside it, the lead longer or shorter than what it goes beside) against
    /// [`row_hash`].
    #[test]
    fn lead_hashes_tables_of_any_length() {
        let mut rng = 0xabcd_u64;
        let len = |rng: &mut u64| match next(rng) % 4 {
            0 => 0,
            _ => (next(rng) % 200) as usize,
        };
        enum T {
            I32(Vec<i32>),
            I16(Vec<i16>),
            U8(Vec<u8>),
        }
        let make = |rng: &mut u64| {
            let n = len(rng);
            match next(rng) % 3 {
                0 => T::I32((0..n).map(|_| next(rng) as i32).collect()),
                1 => T::I16((0..n).map(|_| next(rng) as i16).collect()),
                _ => T::U8((0..n).map(|_| next(rng) as u8).collect()),
            }
        };
        let want = |t: &T, i: usize| match t {
            T::I32(v) => row_hash(v, i),
            T::I16(v) => row_hash(v, i),
            T::U8(v) => row_hash(v, i),
        };
        fn beside<A: Chunks>(l: &mut Lead<A>, t: &T, i: usize) -> u64 {
            match t {
                T::I32(v) => l.beside(&v[..], i),
                T::I16(v) => l.beside(&v[..], i),
                T::U8(v) => l.beside(&v[..], i),
            }
        }
        fn run<A: Chunks>(mut l: Lead<A>, rest: &[T]) -> (u64, Vec<u64>) {
            let got: Vec<u64> = rest
                .iter()
                .enumerate()
                .map(|(i, t)| beside(&mut l, t, 1 + i))
                .collect();
            (l.finish(), got)
        }
        for case in 0..400 {
            let lead = make(&mut rng);
            let rest: Vec<T> = (0..(next(&mut rng) % 5) as usize)
                .map(|_| make(&mut rng))
                .collect();
            let (a, got) = match &lead {
                T::I32(v) => run(Lead::new(&v[..], 0), &rest),
                T::I16(v) => run(Lead::new(&v[..], 0), &rest),
                T::U8(v) => run(Lead::new(&v[..], 0), &rest),
            };
            assert_eq!(a, want(&lead, 0), "case {case}: the lead");
            for (i, t) in rest.iter().enumerate() {
                assert_eq!(got[i], want(t, 1 + i), "case {case}: table {}", 1 + i);
            }
        }
    }

    #[test]
    fn a_zero_row_s_tables() {
        let mut store = ObsStore::new(1);
        let mut block = store.block();
        let mut row = block.row(0);
        write(&mut row);
        let c = &row.counts;
        assert!(c.iter().all(|&x| x == 0));
        for (i, t) in OBS_TABLES[..HASHED_TABLES].iter().enumerate() {
            let zeros = vec![0u8; t.bytes()];
            assert_eq!(
                stored_hash(row.hashes, i),
                table_hash(&zeros, i),
                "{}",
                t.name
            );
        }
        for i in HASHED_TABLES..crate::schema::HASH_ROWS {
            assert_eq!(stored_hash(row.hashes, i), 0);
        }
        assert_eq!(T_COUNTS.elems(), crate::schema::COUNTS);
    }

    #[test]
    fn the_counts_follow_the_rules() {
        let mut store = ObsStore::new(1);
        let mut block = store.block();
        let mut row = block.row(0);
        // Out of combat at a card reward: three deck rows (counts 2, 1, 1), two offered cards,
        // two relics, a potion slot, a map with 4 nodes, 5 legal actions: two offers with ADD_CARD
        // rows, SKIP, a potion use, a CHOOSE_OPTION with no row.
        row.scalars[sc::TURN] = 0;
        row.scalars[sc::DECISION_KIND] = DecisionKind::CardReward as i32;
        for (r, (loc, id, count)) in [
            (Loc::Deck, 5, 2),
            (Loc::Deck, 6, 1),
            (Loc::Deck, 9, 1),
            (Loc::OfferReward, 20, 1),
            (Loc::OfferReward, 21, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let c = &mut row.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
            c[cc::LOC] = loc as i16;
            c[cc::CARD_ID] = id;
            c[cc::COUNT] = count;
        }
        row.relics[rc::RELIC_ID] = 3;
        row.relics[RELIC_COLS + rc::RELIC_ID] = 4;
        row.potions[po::SLOT_EXISTS] = 1;
        for r in 0..4 {
            row.map[r * MAP_COLS + mp::SYMBOL] = 1;
        }
        // A boss ahead (act 1, floor 5) and two next-monster bag rows: three live encounters.
        row.scalars[sc::ACT] = 1;
        row.scalars[sc::FLOOR] = 5;
        row.scalars[sc::ACT_BOSS_ID] = 3;
        for (r, id) in [(0usize, 4i16), (1, 9)] {
            let x = &mut row.bags[r * BAG_COLS..(r + 1) * BAG_COLS];
            x[bg::BAG] = 1;
            x[bg::ID] = id;
            x[bg::P] = 5000;
        }
        let legal = [111 + 3, 111 + 4, 240, 71, 207];
        for a in legal {
            row.mask[a] = 1;
        }
        let rows = [
            (114, DeckChange::AddCard, 20, 0),
            (115, DeckChange::AddCard, 21, 0),
            (115, DeckChange::AddRelic, 0, 7),
            (115, DeckChange::DeferredRemove, 0, 0),
            (130, DeckChange::AddCard, 22, 0), // an illegal slot: ignored
        ];
        for (r, (slot, change, card, relic)) in rows.into_iter().enumerate() {
            let t = &mut row.act_deck[r * ACT_DECK_COLS..(r + 1) * ACT_DECK_COLS];
            t[ad::SLOT] = slot;
            t[ad::CHANGE] = change as i16;
            t[ad::CARD_ID] = card;
            t[ad::RELIC_ID] = relic;
        }
        write(&mut row);
        let c = &row.counts;
        assert_eq!(c[cn::CARD], 5);
        assert_eq!(c[cn::RELIC], 2);
        assert_eq!(c[cn::POTION], 1);
        assert_eq!((c[cn::ROOM], c[cn::MAPNODE], c[cn::MAPNODE_MAP]), (1, 4, 0));
        assert_eq!(c[cn::ACTION], 5);
        assert_eq!(c[cn::XROWS], 1);
        assert_eq!((c[cn::XOPT], c[cn::XBASE]), (2, 3));
        // 1 + 2 options + min(1 deferred, 2) x 3 deck rows.
        assert_eq!(c[cn::XUNIT], 6);
        assert_eq!((c[cn::XENC], c[cn::XY]), (3, 5 * 3));
        assert_eq!(c[cn::XTOK], 5 + 2 + 1 + 1 + 5 + FIXED_TOKENS as i16);
        assert_eq!(c[cn::ORB], 0);
        // 4 deck cards + the widest option's one ADD_CARD + the deferred row.
        assert_eq!(c[cn::XWCARD], 4 + 1 + 1);
        assert_eq!(c[cn::XWRELIC], 2 + 1);
        // At a MAP decision the map's nodes count for `mapnode_map` too; in combat no candidate.
        row.scalars[sc::DECISION_KIND] = DecisionKind::Map as i32;
        write(&mut row);
        assert_eq!(row.counts[cn::MAPNODE_MAP], 4);
        row.scalars[sc::TURN] = 2;
        write(&mut row);
        assert_eq!(row.counts[cn::XROWS], 0);
        assert!(row.counts[cn::XOPT..=cn::XENC].iter().all(|&x| x == 0));
        // The boss behind the player (its reward screen at its floor): two live encounters.
        row.scalars[sc::TURN] = 0;
        row.scalars[sc::FLOOR] = 16;
        write(&mut row);
        assert_eq!(row.counts[cn::XENC], 2);
        // At A20 in Act 3 before the second boss, a trio boss shown: the bags' two, it, the other two.
        row.scalars[sc::ACT] = 3;
        row.scalars[sc::FLOOR] = 40;
        row.scalars[sc::ASCENSION] = 20;
        row.scalars[sc::ACT_BOSS_ID] =
            sts_engine::generated::ids::EncounterId::TimeEater.index() as i32 + 1;
        write(&mut row);
        assert_eq!(row.counts[cn::XENC], 2 + 1 + 2);
        assert_eq!(row.counts[cn::ACTION], 5);
        // Schema 2.0's `orb`: the rows with an `orb_id`, an empty slot's included (EMPTY is an
        // id of its own); the candidate's `xtok` counts them with the other tokens.
        let xtok = row.counts[cn::XTOK];
        for (r, id) in [(0usize, 3i16), (1, 2), (2, 2)] {
            row.orbs[r * ORB_COLS + ob::ORB_ID] = id;
        }
        row.orbs[5 * ORB_COLS + ob::PASSIVE] = 9; // no id: no slot
        write(&mut row);
        assert_eq!(row.counts[cn::ORB], 3);
        assert_eq!(row.counts[cn::XTOK], xtok + 3);
    }
}
