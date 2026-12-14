//! A leaf pass's sizes and identical-row groups from a chunk's derived tables (schema 1.23,
//! [`crate::derive`]) in one pass over the rows: what the trainer's jagged runner needs before a
//! pass (`python/sts_train/encoding/graphs.py` `StaticRunner._env_setup`, `--search-sizes env`),
//! with no device kernel and no host sync, and no chain of small numpy operations either (the
//! numpy version of this, `envsizes.HostSizes`, cost as much as the compiled set-up it
//! replaced: ~3.5 ms a pass of 8,192 rows). `sts_env._native.row_sizes` binds [`sizes`].
//!
//! Per row: its **derived counts** (the `counts` table's named columns, the block's
//! candidate flag anded with the block's kinds (every other bound zero off a candidate), XY
//! recomputed as (`xopt` + `xbase`) x min(`xenc`, `max_enc`) x the Y tokens per encounter +
//! `xfight` x those tokens, XTOK as
//! the row's tokens), its **tokens** (the token columns' sum plus the fixed tokens), its
//! **combat flag** (`scalars.turn` > 0, the two-stack routing). Over the rows: the **groups**
//! (the rows' keys are their tables' hashes folded in the agent's table order; a group's first
//! row in batch order is its representative; `order` the representatives in batch order then
//! the copies in batch order, `inv` each row's place among the representatives: what
//! `graphs.row_groups` and `graphs.group_order` give), **verified byte for byte** when asked
//! (`Params::verify`): every copy's bytes in every table of the subset equal its
//! representative's, else `ok` is false and the caller runs the whole batch (a 64-bit collision;
//! never a wrong pairing). The check reads every copy's ~10 KB (memory-bound: ~6 ms serially for
//! 4,000 copies of an 8,192-row chunk, measured on xxxxxx), so it runs over rayon's global
//! pool when `verify` is [`VERIFY_PARALLEL`], or not at all ([`VERIFY_NONE`]: a collision is
//! about 2e-12 per pass of 8,192 rows, and gives one leaf its representative's value). And the
//! **reductions**
//! `graphs.size_parts` reads: the derived counts summed and maxed (the widths) over four row
//! sets (all rows; the distinct rows; the combat rows; the distinct combat rows), with each set's
//! rows and tokens.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::derive::mix;
use crate::schema::{COUNTS, HASH_COLS, HASH_ROWS, OBS_TABLES, SCALARS, cn, hs, sc};

/// `Params::verify`: no byte check, a serial one, one over rayon's global pool.
pub const VERIFY_NONE: u8 = 0;
pub const VERIFY_SERIAL: u8 = 1;
pub const VERIFY_PARALLEL: u8 = 2;

/// The group map's hasher: the keys are hashes already, so the key is the hash.
#[derive(Default)]
struct Identity(u64);

impl Hasher for Identity {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = mix(self.0, b as u64);
        }
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = x;
    }
}

/// The columns the reductions sum (the named ones) and max (the widths; the rest read as 0).
const SUMMED: usize = cn::NAMED;
const MAXED: [usize; 2] = [cn::XWCARD, cn::XWRELIC];

/// The row sets the reductions cover, in order.
pub const SETS: usize = 4;
pub const SET_ALL: usize = 0;
pub const SET_DISTINCT: usize = 1;
pub const SET_ON: usize = 2;
pub const SET_ON_DISTINCT: usize = 3;

/// What the caller's encoding and block ask for.
#[derive(Clone, Debug, Default)]
pub struct Params<'a> {
    /// The agent's tables as `hashes` rows (indices into `OBS_TABLES`), the key's fold order;
    /// `verify` holds their bytes in the same order.
    pub tables: &'a [usize],
    /// The `counts` columns that are tokens (the encoding's variable types).
    pub token_cols: &'a [usize],
    /// The fixed tokens of every row (GLOBAL, VALUE, PLAYER).
    pub fixed: i64,
    /// The block's decision kinds (`scalars.decision_kind` codes); empty: the block is off and
    /// its columns read as zero.
    pub kinds: &'a [i32],
    /// The block's encounters per group and Y tokens per encounter.
    pub max_enc: i64,
    pub per_enc: i64,
    /// Whether the combat rows are wanted (the routed two-stack pass).
    pub routed: bool,
    /// Whether the groups are wanted (a "count" or "dedup" pass).
    pub groups: bool,
    /// The groups' byte check: `VERIFY_NONE`, `VERIFY_SERIAL` or `VERIFY_PARALLEL`.
    pub verify: u8,
}

/// [`sizes`]' result.
#[derive(Clone, Debug, Default)]
pub struct Sizes {
    /// `[B]`: each row's tokens.
    pub lengths: Vec<i64>,
    /// `[SETS * COUNTS]`: the derived counts summed over each row set (the named columns; the
    /// reserved ones 0).
    pub sums: Vec<i64>,
    /// `[SETS * COUNTS]`: the widths' (`xwcard`, `xwrelic`) maximum over each row set (0 for an
    /// empty set; the other columns 0).
    pub maxes: Vec<i64>,
    /// Per row set: its rows and its tokens.
    pub rows: [i64; SETS],
    pub tokens: [i64; SETS],
    /// `[B]` with `groups`: each row's representative, whether it is one, the order and the
    /// inverse (module docs); empty otherwise.
    pub rep: Vec<i64>,
    pub is_rep: Vec<u8>,
    pub order: Vec<i64>,
    pub inv: Vec<i64>,
    /// The distinct rows (`B` without `groups`) and whether every group verified.
    pub distinct: usize,
    pub ok: bool,
    /// `[B]` with `routed`: the combat rows; empty otherwise.
    pub on: Vec<u8>,
}

/// The sizes of a chunk of `B` rows: `counts [B, COUNTS]`, `hashes [B, HASH_ROWS, 2]`, `scalars
/// [B, SCALARS]` (the derived tables and the scalars as the env wrote them, flat), `verify` one
/// `[B, bytes]` slice per table of `p.tables` (the rows' bytes, for the groups' check; may be
/// empty when `p.groups` is false). Panics on a length that does not match `B`.
pub fn sizes(
    counts: &[i16],
    hashes: &[i32],
    scalars: &[i32],
    verify: &[&[u8]],
    p: &Params,
) -> Sizes {
    let b = counts.len() / COUNTS;
    assert_eq!(counts.len(), b * COUNTS, "counts rows");
    assert_eq!(hashes.len(), b * HASH_ROWS * HASH_COLS, "hashes rows");
    assert_eq!(scalars.len(), b * SCALARS, "scalars rows");
    if p.groups && p.verify != VERIFY_NONE {
        assert_eq!(verify.len(), p.tables.len(), "a verify slice per table");
    }
    let block_on = !p.kinds.is_empty();
    let mut out = Sizes {
        lengths: vec![0; b],
        sums: vec![0; SETS * COUNTS],
        maxes: vec![0; SETS * COUNTS],
        distinct: b,
        ok: true,
        ..Sizes::default()
    };
    // The groups first (the row sets below read `is_rep`).
    let mut is_rep = vec![1u8; b];
    if p.groups && b > 0 {
        let mut rep = vec![0i64; b];
        let mut first: HashMap<u64, usize, BuildHasherDefault<Identity>> =
            HashMap::with_capacity_and_hasher(b, BuildHasherDefault::default());
        for r in 0..b {
            let h = &hashes[r * HASH_ROWS * HASH_COLS..(r + 1) * HASH_ROWS * HASH_COLS];
            let mut key = 0u64;
            for (i, &t) in p.tables.iter().enumerate() {
                let x = (h[t * HASH_COLS + hs::HI] as u32 as u64) << 32
                    | h[t * HASH_COLS + hs::LO] as u32 as u64;
                key = if i == 0 { x } else { mix(key, x) };
            }
            let f = *first.entry(key).or_insert(r);
            rep[r] = f as i64;
            if f != r {
                is_rep[r] = 0;
            }
        }
        // The check: every copy's bytes are its representative's in every table.
        if p.verify != VERIFY_NONE {
            for (v, &t) in verify.iter().zip(p.tables) {
                assert_eq!(v.len(), b * OBS_TABLES[t].bytes(), "a verify slice's bytes");
            }
        }
        let same = |r: usize| {
            let f = rep[r] as usize;
            verify.iter().zip(p.tables).all(|(v, &t)| {
                let n = OBS_TABLES[t].bytes();
                v[r * n..(r + 1) * n] == v[f * n..(f + 1) * n]
            })
        };
        let copies = || (0..b).filter(|&r| is_rep[r] == 0);
        out.ok = match p.verify {
            VERIFY_NONE => true,
            VERIFY_SERIAL => copies().all(same),
            _ => {
                use rayon::prelude::*;
                let rows: Vec<usize> = copies().collect();
                rows.par_iter().all(|&r| same(r))
            }
        };
        let distinct = is_rep.iter().filter(|&&x| x != 0).count();
        let mut order = Vec::with_capacity(b);
        let mut rank = vec![0i64; b]; // a representative's place among them
        for (r, &x) in is_rep.iter().enumerate() {
            if x != 0 {
                rank[r] = order.len() as i64;
                order.push(r as i64);
            }
        }
        order.extend(
            is_rep
                .iter()
                .enumerate()
                .filter(|&(_, &x)| x == 0)
                .map(|(r, _)| r as i64),
        );
        let inv: Vec<i64> = rep.iter().map(|&f| rank[f as usize]).collect();
        out.rep = rep;
        out.order = order;
        out.inv = inv;
        out.distinct = distinct;
        out.is_rep = is_rep.clone();
    }
    if p.routed {
        out.on = vec![0; b];
    }
    let mut d = [0i64; COUNTS];
    for r in 0..b {
        let c = &counts[r * COUNTS..(r + 1) * COUNTS];
        for (k, x) in c.iter().enumerate() {
            d[k] = *x as i64;
        }
        let len: i64 = p.token_cols.iter().map(|&k| d[k]).sum::<i64>() + p.fixed;
        out.lengths[r] = len;
        let kind = scalars[r * SCALARS + sc::DECISION_KIND];
        let cand = block_on && d[cn::XROWS] != 0 && p.kinds.contains(&kind);
        if cand {
            d[cn::XY] = ((d[cn::XOPT] + d[cn::XBASE]) * d[cn::XENC].min(p.max_enc) + d[cn::XFIGHT])
                * p.per_enc;
            d[cn::XTOK] = len;
        } else {
            d[cn::XROWS..=cn::XENC].fill(0);
        }
        let on = scalars[r * SCALARS + sc::TURN] > 0;
        if p.routed {
            out.on[r] = on as u8;
        }
        let distinct = is_rep[r] != 0;
        for s in 0..SETS {
            let member = match s {
                SET_ALL => true,
                SET_DISTINCT => p.groups && distinct,
                SET_ON => p.routed && on,
                _ => p.routed && p.groups && on && distinct,
            };
            if !member {
                continue;
            }
            out.rows[s] += 1;
            out.tokens[s] += len;
            let sums = &mut out.sums[s * COUNTS..s * COUNTS + SUMMED];
            for (acc, x) in sums.iter_mut().zip(&d[..SUMMED]) {
                *acc += x;
            }
            for k in MAXED {
                let m = &mut out.maxes[s * COUNTS + k];
                if d[k] > *m {
                    *m = d[k];
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffers::ObsStore;
    use crate::derive::{row_hash, write};
    use crate::schema::{CARD_COLS, DecisionKind, HASHED_TABLES, Loc, OBS_TABLES, cc};

    /// Rows with a few deck cards, legal actions and act-deck rows, derived by the env's rule.
    fn store(n: usize) -> ObsStore {
        let mut s = ObsStore::new(n);
        let mut block = s.block();
        for i in 0..n {
            let mut row = block.row(i);
            row.scalars[sc::TURN] = if i % 4 == 3 { 2 } else { 0 };
            row.scalars[sc::DECISION_KIND] = (if i % 5 == 0 {
                DecisionKind::Shop
            } else {
                DecisionKind::CardReward
            }) as i32;
            for r in 0..(1 + i % 3) {
                let c = &mut row.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
                c[cc::LOC] = Loc::Deck as i16;
                c[cc::CARD_ID] = 5 + r as i16;
                c[cc::COUNT] = 1;
            }
            row.mask[240] = 1;
            row.mask[111 + (i % 2)] = 1;
            let t = &mut row.act_deck[..8];
            t[0] = 111 + (i % 2) as i16;
            t[1] = crate::schema::DeckChange::AddCard as i16;
            t[2] = 9;
            write(&mut row);
        }
        let _ = &mut block;
        // Copies: row 9 is row 3, row 7 is row 1 (every table, the derived ones included).
        if n > 9 {
            copy_row(&mut s, 9, 3);
            copy_row(&mut s, 7, 1);
        }
        s
    }

    fn copy_row(s: &mut ObsStore, dst: usize, src: usize) {
        use crate::buffers::OBS_ELEMS as E;
        macro_rules! cp {
            ($f:ident, $n:expr) => {
                let n = $n;
                s.$f.copy_within(src * n..(src + 1) * n, dst * n);
            };
        }
        cp!(scalars, E[0]);
        cp!(cards, E[1]);
        cp!(cards_b, E[2]);
        cp!(hand_dmg, E[3]);
        cp!(monsters, E[4]);
        cp!(powers, E[5]);
        cp!(potions, E[6]);
        cp!(options, E[7]);
        cp!(relics, E[8]);
        cp!(map, E[9]);
        cp!(mask, E[10]);
        cp!(paths, E[11]);
        cp!(bags, E[12]);
        cp!(cards_draw, E[13]);
        cp!(next_hand, E[14]);
        cp!(act_deck, E[15]);
        cp!(orbs, E[16]);
        cp!(intents, E[17]);
        cp!(counts, E[18]);
        cp!(hashes, E[19]);
        const { assert!(E.len() == 20) };
    }

    fn slices(s: &ObsStore, tables: &[usize]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for &t in tables {
            let mut v = Vec::new();
            match OBS_TABLES[t].name {
                "scalars" => s.scalars.iter().for_each(|x| v.extend(x.to_le_bytes())),
                "cards" => s.cards.iter().for_each(|x| v.extend(x.to_le_bytes())),
                "mask" => v.extend_from_slice(&s.mask),
                "act_deck" => s.act_deck.iter().for_each(|x| v.extend(x.to_le_bytes())),
                other => panic!("{other}"),
            }
            out.push(v);
        }
        out
    }

    #[test]
    fn groups_sums_and_the_check() {
        let n = 12;
        let s = store(n);
        let tables = [0usize, 1, 10, 15]; // scalars, cards, mask, act_deck
        assert!(tables.iter().all(|&t| t < HASHED_TABLES));
        let v = slices(&s, &tables);
        let verify: Vec<&[u8]> = v.iter().map(|x| x.as_slice()).collect();
        let token_cols = [
            cn::MONSTER,
            cn::CARD,
            cn::POWER,
            cn::RELIC,
            cn::POTION,
            cn::OPTION,
            cn::ROOM,
            cn::ACTION,
            cn::ORB,
        ];
        let kinds = [DecisionKind::CardReward as i32, DecisionKind::Shop as i32];
        let p = Params {
            tables: &tables,
            token_cols: &token_cols,
            fixed: 3,
            kinds: &kinds,
            max_enc: 14,
            per_enc: 1,
            routed: true,
            groups: true,
            verify: VERIFY_SERIAL,
        };
        let out = sizes(&s.counts, &s.hashes, &s.scalars, &verify, &p);
        assert!(out.ok);
        // Rows i and i + 6 are byte-equal (the pattern repeats every 6 rows but the turn every 4: lcm 12 > n, so
        // only the rows whose turn pattern agrees): check against the bytes directly.
        let bytes = |i: usize| -> Vec<u8> {
            let mut b = Vec::new();
            for x in &v {
                let m = x.len() / n;
                b.extend_from_slice(&x[i * m..(i + 1) * m]);
            }
            b
        };
        let mut first: Vec<usize> = Vec::new();
        for i in 0..n {
            first.push((0..=i).find(|&j| bytes(j) == bytes(i)).unwrap());
        }
        assert_eq!(out.rep, first.iter().map(|&f| f as i64).collect::<Vec<_>>());
        let reps: Vec<i64> = (0..n)
            .filter(|&i| first[i] == i)
            .map(|i| i as i64)
            .collect();
        assert_eq!(out.distinct, reps.len());
        assert_eq!(&out.order[..reps.len()], &reps[..]);
        assert_eq!(
            out.inv[7],
            reps.iter().position(|&r| r == first[7] as i64).unwrap() as i64
        );
        // The tokens: cards + 2 actions + 3 fixed (rows 7 and 9 are rows 1 and 3).
        let src = |i: usize| match i {
            9 => 3,
            7 => 1,
            i => i,
        };
        for i in 0..n {
            assert_eq!(out.lengths[i], (1 + src(i) % 3) as i64 + 2 + 3);
        }
        assert_eq!(
            (out.rep[9], out.rep[7], out.is_rep[9], out.is_rep[7]),
            (3, 1, 0, 0)
        );
        assert_eq!(out.rows[SET_ALL], n as i64);
        assert_eq!(
            out.rows[SET_ON],
            (0..n).filter(|&i| src(i) % 4 == 3).count() as i64
        );
        assert_eq!(out.tokens[SET_ALL], out.lengths.iter().sum::<i64>());
        // The block: candidates out of combat with a legal ADD_CARD row; XY = (1 option + 1 base) x 14.
        let all = &out.sums[SET_ALL * COUNTS..(SET_ALL + 1) * COUNTS];
        let cands = (0..n).filter(|&i| src(i) % 4 != 3).count() as i64;
        assert_eq!(all[cn::XROWS], cands);
        assert_eq!(all[cn::XY], 0); // no bag row and no boss shown: no live encounter
        assert_eq!(
            all[cn::XTOK],
            (0..n)
                .filter(|&i| src(i) % 4 != 3)
                .map(|i| out.lengths[i])
                .sum::<i64>()
        );
        assert_eq!(out.maxes[SET_ALL * COUNTS + cn::XWCARD], 3 + 1);
        // The kinds tighten: SHOP alone keeps rows 0, 5, 10 (all out of combat; 7 and 9 copy 1 and 3).
        let shop = [DecisionKind::Shop as i32];
        let q = Params {
            kinds: &shop,
            ..p.clone()
        };
        let out2 = sizes(&s.counts, &s.hashes, &s.scalars, &verify, &q);
        assert_eq!(out2.sums[cn::XROWS], 3);
        assert_eq!(out2.sums[SET_DISTINCT * COUNTS + cn::XROWS], 3);
        // The block off: its columns zero; no groups, no on.
        let r = Params {
            kinds: &[],
            groups: false,
            routed: false,
            ..p.clone()
        };
        let out3 = sizes(&s.counts, &s.hashes, &s.scalars, &[], &r);
        assert_eq!(out3.sums[cn::XUNIT], 0);
        assert!(out3.rep.is_empty() && out3.on.is_empty() && out3.distinct == n && out3.ok);
        assert_eq!(out3.rows[SET_DISTINCT], 0);
        // A collision: two rows with equal hashes but different bytes fail the check.
        let mut s2 = store(2);
        s2.hashes
            .copy_within(0..HASH_ROWS * HASH_COLS, HASH_ROWS * HASH_COLS);
        s2.cards[CARD_COLS + cc::CARD_ID] = 77; // row 1 differs in its cards
        let v2 = slices(&s2, &tables);
        let verify2: Vec<&[u8]> = v2.iter().map(|x| x.as_slice()).collect();
        let out4 = sizes(&s2.counts, &s2.hashes, &s2.scalars, &verify2, &p);
        assert!(!out4.ok && out4.distinct == 1);
        let par = Params {
            verify: VERIFY_PARALLEL,
            ..p.clone()
        };
        assert!(!sizes(&s2.counts, &s2.hashes, &s2.scalars, &verify2, &par).ok);
        assert!(sizes(&s.counts, &s.hashes, &s.scalars, &verify, &par).ok);
        let none = Params {
            verify: VERIFY_NONE,
            ..p.clone()
        };
        assert!(sizes(&s2.counts, &s2.hashes, &s2.scalars, &[], &none).ok);
        // (The env's own hashes never collide here: re-deriving row 1 restores distinct rows.)
        let h = row_hash(&s2.cards[CARD_COLS..2 * CARD_COLS], 1);
        assert_ne!(h, row_hash(&s2.cards[..CARD_COLS], 1));
    }
}
