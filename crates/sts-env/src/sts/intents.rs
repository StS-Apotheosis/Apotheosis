//! The monsters' intents as distributions (schema 2.1; stage 3 of the Runic Dome chapter,
//! docs/research/2026-12-11-runic-dome/intents-table-spec.md §1): the `intents` table and the
//! four `scalars` sums ([`crate::schema::ic`], `scalars` 66-69), from the engine's
//! `sts_engine::move_dist` (the player's knowledge of a monster's current move and of the one
//! after it), `abstract_monster::displayed_damage` (the number a move would display now) and
//! `monsters::move_effects` (what a move would do).
//!
//! **Not through [`super::view::PublicView`]:** `P(next)` runs the class's own script on the
//! monster and puts it back (`move_dist::next` needs the game mutably), so this writer reads
//! the engine game itself, as the free-kill export does. What it writes is still a function of
//! the public state alone: `move_dist`'s answers are (its module docs and tests), the displayed
//! number is computed from a base damage the player has seen (or the midpoint of its range
//! until then), `move_effects` reads public amounts, and the rows' order is by the written `p`
//! and the move. `tests/it/sts_intents.rs` holds the table to it (the rows byte-identical when
//! the hidden streams are reseeded, when the true move under Runic Dome is any outcome of the
//! belief, when an unseen rolled amount is any value of its range, and when the non-public AI
//! fields are perturbed).
//!
//! **An amount the player has not seen** (the spec's 1.3): a class that rolls a base damage per
//! monster in its constructor (`MonsterClass::rolled_damage`: the Louses' bite, the Darkling's
//! Nip) shows it only through that attack's intent or hit. The engine keeps the public fact
//! "seen" with the monster (`MonsterKnow::rolled_seen`: set where the number of the attack's
//! intent is computed while intents are drawn and tells the base, and where the attack is
//! executed and its hit tells the base; not under the player's Intangible, which shows 1 for
//! every base, nor where Buffer, Torii or Tungsten Rod flatten the hit: when in doubt, not
//! seen); until then every `dmg` of that move, the sums and the rows' order use the midpoint of
//! the roll's range at the run's ascension (rounded half up) in place of the base damage,
//! through `displayed_damage` like any other. While the attack's intent is on screen (the
//! monster holds the rolled attack and the intents are drawn) its rows are the number on
//! screen, read from the screen's own field (`intentDmg`, what `monsters.intent_dmg` shows),
//! never computed from the amount, whether or not that number tells the base (it is public
//! either way, and a determinized world keeps it: its amount is drawn from the values that
//! display it); under the research switch, where the engine sees Dome and records nothing,
//! this is what shows the number of the true move (an attack shown under the switch and
//! replaced before it was executed is forgotten again: research only).
//!
//! **The cache** ([`IntentsCache`], the spec's 1.5). `P(next)` runs the class's script a
//! hundred times (microseconds a monster), so each monster's answer is kept with the episode
//! (an env's own: one slot a monster, cleared at the episode's start and copied with it, as the
//! bags' cache is) beside a copy of **everything the computation reads** ([`Key`]), and
//! recomputed only when that copy differs at an encode. **A search-pool slot keeps none of its
//! own** (`mark_pool_slot`, as for the `paths` records): its answers live in its worker
//! thread's table ([`ThreadTable`]: by content, a few hundred answers), because a leaf past END
//! TURN holds a monster state its root never held (every monster's set move is new) while its
//! siblings, and the thread's other roots, mostly hold the same few. The key: the monster's
//! own script state (its class, AI fields, set move, the history's last three entries and
//! whether there are fewer, `halfDead`, its place in the list), the run's ascension, NOW as the
//! player knows it under Dome (the belief, whole), the roster (every listed monster's handle,
//! class, set move and its dying, dead, escaped, escaping and half-dead flags, in list order)
//! and, by class ([`reads`]), what else a script reads: its own HP (Champ, the Time Eater), the
//! group's (the Mystic), the player's HP (Hexaghost) or powers (Spire Growth), its own powers
//! (the Exploder, the Transient). A class not on [`reads`]' list of the classes read for this
//! gets all of them, so a new class is cached soundly, if less often, until someone reads its
//! script for the list. `P(next)` is a forecast from the state as it stands, so the key is
//! what makes the cache recompute when that public state moves, not once a turn. The key
//! holds the true move under Dome too: a hidden value in a key only decides when to recompute,
//! never what is written. `tests/it/sts_intents.rs` compares the cached table with a fresh one
//! at every decision of fights over every audited class, in the env and in copies of its
//! episode; and in a build with debug assertions (the `opt` profile every test and campaign
//! runs) every eighth hit recomputes and compares.
//!
//! **Which monsters write rows** (the table's doc): a monster row whose intent the game draws
//! or would draw but for Runic Dome, of a class whose move distributions are audited, whose
//! current move the engine can name as the player knows it (not `NowSource::Unrecorded`) and
//! whose two distributions are exact (`MoveDist::inexact` unset: the engine's tests hold
//! every class's rolls exact; `P(next)` is inexact when it mixes over a belief in
//! `ai_conflict`, two paths to one move having left different fields). A monster writes all
//! its rows or none, and adds to the four sums only when it writes.

use super::view::PublicView;
use crate::buffers::ObsRow;
use crate::layout::MAX_MONSTERS;
use crate::schema::{
    INTENT_CAP, INTENT_COLS, INTENT_ROWS, INTENT_WHEN_NEXT, INTENT_WHEN_NOW, ic, sc,
};
use sts_engine::game::Game;
use sts_engine::generated::enums::{Intent, RoomPhase};
use sts_engine::generated::ids::MonsterId;
use sts_engine::generated::monsters::MOVES;
use sts_engine::monsters::move_effects::{MoveEffects, try_move_effects};
use sts_engine::monsters::{self, EnemyMoveInfo, MonRef, MonsterAi, abstract_monster};
use sts_engine::move_dist::{self, MOVE_DIST_CAP, MoveDist, NowSource};

/// `p`'s unit: a probability of 1.
pub const P_UNIT: i16 = 10000;

/// The most moves one class has in the vocabulary (checked at compile time).
const CLASS_MOVES: usize = 12;

/// Each class's moves in the vocabulary: their indices into [`MOVES`] and how many (the
/// vocabulary is in `ids.lock` order, so a class's moves need not be adjacent).
const MOVES_OF: [([u16; CLASS_MOVES], u8); MonsterId::COUNT] = {
    let mut of = [([0u16; CLASS_MOVES], 0u8); MonsterId::COUNT];
    let mut i = 0;
    while i < MOVES.len() {
        let m = MOVES[i].monster as usize;
        let n = of[m].1 as usize;
        assert!(n < CLASS_MOVES, "a class with more moves than CLASS_MOVES");
        of[m].0[n] = i as u16;
        of[m].1 += 1;
        i += 1;
    }
    of
};

/// The `move_id` code of a class's move byte: its vocabulary id plus one
/// (`MoveId::of(id, byte)` + 1, as `monsters.last_move_1` codes it, without the scan of the
/// whole vocabulary); 0 for a byte the vocabulary does not hold.
pub fn move_code(id: MonsterId, byte: i8) -> i16 {
    let (list, n) = &MOVES_OF[id as usize];
    for &k in &list[..*n as usize] {
        if MOVES[k as usize].byte == byte {
            return k as i16 + 1;
        }
    }
    0
}

/// Whether an intent draws a damage number (J:monsters/AbstractMonster.java:824-846; the
/// `monsters` table's rule, `view::displayed_intent`).
fn attacks(i: Intent) -> bool {
    matches!(
        i,
        Intent::Attack | Intent::AttackBuff | Intent::AttackDebuff | Intent::AttackDefend
    )
}

/// `p` as the table writes it: units of 1/10000, rounded to nearest, at least 1 when not zero.
pub fn p_units(p: f64) -> i16 {
    if p <= 0.0 {
        return 0;
    }
    ((p * P_UNIT as f64).round() as i64).clamp(1, P_UNIT as i64) as i16
}

/// One outcome of a distribution as its row holds it.
#[derive(Clone, Copy)]
struct Entry {
    mv: EnemyMoveInfo,
    p: f64,
    units: i16,
    /// The base damage the player knows: the move's, or the midpoint of an unseen roll's range.
    base: i32,
    dmg: i32,
    hits: i32,
}

impl Entry {
    const BLANK: Entry = Entry {
        mv: EnemyMoveInfo {
            next_move: -1,
            intent: Intent::Debug,
            base_damage: -1,
            multiplier: 0,
            is_multi_damage: false,
        },
        p: 0.0,
        units: 0,
        base: -1,
        dmg: 0,
        hits: 0,
    };
}

/// A monster's rolled attack while the player has not seen its base damage (the module docs):
/// what the rows of that move hold in the amount's place.
#[derive(Clone, Copy)]
struct Unseen {
    /// The attack's move byte.
    mv: i8,
    /// The midpoint of the roll's range: the base the rows are computed and ordered with.
    mid: i32,
    /// While that attack's intent is on screen: the number on screen (the screen's own
    /// `intentDmg`, public whether or not it tells the base), which the rows show as it is.
    shown: Option<i32>,
}

/// The four sums' two halves for one horizon.
#[derive(Clone, Copy, Default)]
struct Sums {
    exp: f64,
    max: i32,
}

/// The outcomes of `d` with a probability, as rows hold them, in the table's order: by the
/// written `p`, highest first, ties by move byte, then by the icon, the base damage and the
/// hits (so the order is a function of the rows alone, never of the order the enumeration met
/// the outcomes in). `unseen` is the monster's rolled attack while the player has not seen the
/// amount ([`Unseen`]): that move's base damage is read nowhere. Returns how many.
fn entries(
    g: &Game,
    m: MonRef,
    d: &MoveDist,
    unseen: Option<Unseen>,
    out: &mut [Entry; MOVE_DIST_CAP],
) -> usize {
    let mut n = 0;
    for o in d.iter() {
        let units = p_units(o.p);
        if units == 0 {
            continue;
        }
        let unseen = unseen.filter(|u| u.mv == o.mv.next_move);
        let base = unseen.map_or(o.mv.base_damage, |u| u.mid);
        let (dmg, hits) = if attacks(o.mv.intent) {
            let hits = if o.mv.is_multi_damage {
                o.mv.multiplier
            } else {
                1
            };
            let dmg = match unseen.and_then(|u| u.shown) {
                Some(shown) => shown,
                None => abstract_monster::displayed_damage(g, m, base),
            };
            (dmg, hits)
        } else {
            (0, 0)
        };
        let e = Entry {
            mv: o.mv,
            p: o.p,
            units,
            base,
            dmg,
            hits,
        };
        // Insertion sort (at most eight entries).
        let key = |e: &Entry| {
            (
                -(e.units as i32),
                e.mv.next_move,
                e.mv.intent.index(),
                e.base,
                e.hits,
            )
        };
        let mut k = n;
        while k > 0 && key(&out[k - 1]) > key(&e) {
            out[k] = out[k - 1];
            k -= 1;
        }
        out[k] = e;
        n += 1;
    }
    n
}

/// Writes one (monster, when) group's rows from `*row` on, at most [`INTENT_CAP`]; returns the
/// group's part of the sums, over every entry.
#[allow(clippy::too_many_arguments)]
fn put_group(
    g: &Game,
    m: MonRef,
    id: MonsterId,
    monster_row: usize,
    when: i16,
    list: &[Entry],
    table: &mut [i16],
    row: &mut usize,
) -> Sums {
    let mut sums = Sums::default();
    for (k, e) in list.iter().enumerate() {
        let total = e.dmg.saturating_mul(e.hits);
        sums.exp += e.p * total as f64;
        sums.max = sums.max.max(total);
        if k >= INTENT_CAP {
            continue;
        }
        let code = move_code(id, e.mv.next_move);
        debug_assert!(
            code != 0,
            "{id:?} set move {}, which its vocabulary does not hold",
            e.mv.next_move
        );
        if code == 0 || *row >= INTENT_ROWS {
            continue;
        }
        let x = &mut table[*row * INTENT_COLS..(*row + 1) * INTENT_COLS];
        *row += 1;
        x[ic::MOVE_ID] = code;
        x[ic::MONSTER] = monster_row as i16;
        x[ic::WHEN] = when;
        x[ic::P] = e.units;
        x[ic::ICON] = e.mv.intent.index() as i16 + 1;
        x[ic::DMG] = super::encode::sat16(e.dmg);
        x[ic::HITS] = super::encode::sat16(e.hits);
        let fx = try_move_effects(g, m, e.mv.next_move).unwrap_or(MoveEffects::NONE);
        for (c, v) in fx.numbers().into_iter().enumerate() {
            x[ic::BLOCK + c] = super::encode::sat16(v);
        }
        for (c, v) in fx.flag_bits().into_iter().enumerate() {
            x[ic::SPLIT + c] = v as i16;
        }
    }
    sums
}

/// What a class's move-setting code (`get_move`, `script_after` and the helpers they call) reads
/// beyond what every key holds (its own monster's script state and the roster): the numbers
/// that move while a monster's script state stands still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reads {
    /// The monster's own HP and max HP.
    pub own_hp: bool,
    /// Every listed monster's HP and max HP.
    pub group_hp: bool,
    /// The player's HP and max HP.
    pub player_hp: bool,
    /// The player's powers (ids and amounts).
    pub player_powers: bool,
    /// The monster's own powers (ids and amounts).
    pub own_powers: bool,
}

impl Reads {
    const NOTHING: Reads = Reads {
        own_hp: false,
        group_hp: false,
        player_hp: false,
        player_powers: false,
        own_powers: false,
    };
    const EVERYTHING: Reads = Reads {
        own_hp: true,
        group_hp: true,
        player_hp: true,
        player_powers: true,
        own_powers: true,
    };
}

/// [`Reads`] of class `id`: what the cache's key holds of them for the class. Every ported
/// class was read for it on 2026-12-12, once the three audits had written their
/// `script_after` hooks (each class's `get_move`, `script_after` and the helpers of its file
/// they call; docs/research/2026-12-11-runic-dome/monster-moves.md section 3.5, "Other state
/// the scripts read"): the classes named with nothing read their own fields and history, the
/// roster (who is listed, dying, escaping, half dead; a Sentry's and a Darkling's place; the
/// daggers' moves a Reptomancer counts) and nothing else. **A class not named here gets
/// everything**, so the cache is sound for a class nobody read and only its hit rate waits
/// for its entry (`what_the_key_leaves_out_moves_no_answer` in `tests/it/sts_intents.rs`
/// moves what a named class's key leaves out and sees no `P(next)` move).
fn reads(id: MonsterId) -> Reads {
    use MonsterId as M;
    match id {
        // Below half its max HP: Anger once, then Execute (J:monsters/city/Champ.java:259-264);
        // Haste once (J:monsters/beyond/TimeEater.java:170-173).
        M::Champ | M::TimeEater => Reads {
            own_hp: true,
            ..Reads::NOTHING
        },
        // The Mystic heals when the group misses more than a threshold of HP
        // (J:monsters/city/Healer.java:142-160).
        M::Healer => Reads {
            group_hp: true,
            ..Reads::NOTHING
        },
        // ACTIVATE's successor is the Divider, whose base damage is the player's HP / 12 + 1
        // (J:monsters/exordium/Hexaghost.java:191).
        M::Hexaghost => Reads {
            player_hp: true,
            ..Reads::NOTHING
        },
        // Spire Growth (the id `Serpent`): Constrict while the player has no Constricted
        // (J:monsters/beyond/SpireGrowth.java:94-106).
        M::Serpent => Reads {
            player_powers: true,
            ..Reads::NOTHING
        },
        // No successor once its own countdown power is at 1 (their `script_after` hooks read
        // it): the Exploder's Explosive, the Transient's Fading.
        M::Exploder | M::Transient => Reads {
            own_powers: true,
            ..Reads::NOTHING
        },
        M::AcidSlimeL
        | M::AcidSlimeM
        | M::AcidSlimeS
        | M::AwakenedOne
        | M::BanditBear
        | M::BanditChild
        | M::BanditLeader
        | M::BookOfStabbing
        | M::BronzeAutomaton
        | M::BronzeOrb
        | M::Byrd
        | M::Centurion
        | M::Chosen
        | M::CorruptHeart
        | M::Cultist
        | M::Dagger
        | M::Darkling
        | M::Deca
        | M::Donu
        | M::FungiBeast
        | M::FuzzyLouseDefensive
        | M::FuzzyLouseNormal
        | M::GiantHead
        | M::GremlinFat
        | M::GremlinLeader
        | M::GremlinNob
        | M::GremlinThief
        | M::GremlinTsundere
        | M::GremlinWarrior
        | M::GremlinWizard
        | M::JawWorm
        | M::Lagavulin
        | M::Looter
        | M::Maw
        | M::Mugger
        | M::Nemesis
        | M::OrbWalker
        | M::Reptomancer
        | M::Repulsor
        | M::Sentry
        | M::ShelledParasite
        | M::SlaverBlue
        | M::SlaverBoss
        | M::SlaverRed
        | M::SlimeBoss
        | M::SnakePlant
        | M::Snecko
        | M::SphericGuardian
        | M::SpikeSlimeL
        | M::SpikeSlimeM
        | M::SpikeSlimeS
        | M::Spiker
        | M::SpireShield
        | M::SpireSpear
        | M::TheCollector
        | M::TheGuardian
        | M::TorchHead
        | M::WrithingMass => Reads::NOTHING,
        _ => Reads::EVERYTHING,
    }
}

/// [`reads`] of class `id` (the tests move what a class's key leaves out and see no `P(next)`
/// move).
pub fn key_reads(id: MonsterId) -> Reads {
    reads(id)
}

/// Everything `P(next)` of one monster reads (the module docs, "The cache"): equal keys, equal
/// answers.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    id: MonsterId,
    /// The run's ascension (the scripts' thresholds and amounts): the same all episode long,
    /// here so that equal keys are equal answers whatever game they came from.
    ascension: i32,
    /// Runic Dome held, and the research switch's NEXT (the move after the true move).
    dome: bool,
    shown_under_dome: bool,
    held: Option<EnemyMoveInfo>,
    /// The history's last three entries, most recent first (-1 where it is shorter), and its
    /// length up to three: the scripts read the last two (`lastMove`, `lastMoveBefore`,
    /// `lastTwoMoves`).
    hist: [i8; 3],
    hist_len: u8,
    half_dead: bool,
    /// `escapeNext` (the gremlins' scripts turn to ESCAPE on it).
    escape_next: bool,
    /// The monster's index in the list and the list's length (Darkling, Sentry).
    list_pos: u16,
    list_len: u16,
    /// By [`reads`]: the monster's own HP and max HP, else zeros.
    hp: (i32, i32),
    /// A hash of the roster: every listed monster's handle, class, flags and set move in list
    /// order (a script that names another monster by its handle, as Gremlin Leader's
    /// `gremlins` do, reads the same monster under an equal key; a Reptomancer counts the
    /// daggers that hold EXPLODE), and by [`reads`] the group's HP numbers.
    roster: u64,
    /// By [`reads`]: a hash of the player's HP and max HP and of the player's powers, else 0.
    player: u64,
    /// By [`reads`]: a hash of the monster's own powers, else 0.
    own_powers: u64,
    ai: MonsterAi,
    /// A hash of the bases of the monster's `damage` list: the scripts set their attacks with
    /// them. Functions of the ascension but for the base a Louse or a Darkling rolled at
    /// construction (mirrored in `ai`, and a determinized world draws an unseen one again:
    /// `sts_engine::determinize::set_rolled` writes both) and an entry a turn computes
    /// (Hexaghost's Divider).
    damage: u64,
    /// The belief `P(next)` mixes over under Dome. A visible intent already has its NOW in
    /// `held` and `ai`, so it needs no distribution to initialize or compare.
    now: Option<MoveDist>,
}

impl Key {
    /// The key of the monster at list index `k`, whose NOW is `now`.
    fn of(g: &Game, k: usize, now: &MoveDist, dome: bool, shown_under_dome: bool) -> Key {
        use crate::derive::{K1, finalize, mix};
        let mo = &g.mons.list[k];
        let what = reads(mo.id);
        let pair = |a: i32, b: i32| u64::from(a as u32) | u64::from(b as u32) << 32;
        let mut roster = K1;
        for x in &g.mons.list {
            let flags = x.c.is_dying as u64
                | (x.c.is_dead as u64) << 1
                | (x.escaped as u64) << 2
                | (x.c.is_escaping as u64) << 3
                | (x.c.half_dead as u64) << 4;
            let held = x.move_.map_or(0x100, |mv| mv.next_move as u8 as u64);
            roster = mix(
                roster,
                x.id as u64 | flags << 8 | u64::from(x.r.0) << 16 | held << 32,
            );
            if what.group_hp {
                roster = mix(roster, pair(x.c.hp, x.c.max_hp));
            }
        }
        let powers = |list: &[sts_engine::powers::PowerRef]| {
            let mut h = K1;
            for &pw in list {
                let pw = &g.powers[pw];
                h = mix(h, pair(pw.id.index() as i32, pw.amount));
            }
            finalize(h ^ list.len() as u64)
        };
        let mut player = 0;
        if what.player_hp {
            player = mix(K1, pair(g.player.c.hp, g.player.c.max_hp));
        }
        if what.player_powers {
            player = mix(player ^ K1, powers(&g.player.c.powers));
        }
        let own_powers = if what.own_powers {
            powers(&mo.c.powers)
        } else {
            0
        };
        let h = &mo.move_history;
        let at = |i: usize| h.len().checked_sub(i + 1).map_or(-1, |j| h[j]);
        Key {
            id: mo.id,
            ascension: g.ascension_level,
            dome,
            shown_under_dome,
            held: mo.move_,
            hist: [at(0), at(1), at(2)],
            hist_len: h.len().min(3) as u8,
            half_dead: mo.c.half_dead,
            escape_next: mo.escape_next,
            list_pos: k as u16,
            list_len: g.mons.list.len() as u16,
            hp: if what.own_hp {
                (mo.c.hp, mo.c.max_hp)
            } else {
                (0, 0)
            },
            roster: finalize(roster),
            player,
            own_powers,
            ai: mo.ai.clone(),
            damage: finalize(
                mo.damage
                    .iter()
                    .fold(K1, |h, d| mix(h, u64::from(d.base as u32))),
            ),
            now: (dome && !shown_under_dome).then(|| now.clone()),
        }
    }
}

/// One monster's cached `P(next)`.
#[derive(Clone, Debug)]
struct Cached {
    m: MonRef,
    key: Key,
    next: MoveDist,
}

/// The sets of a worker thread's table and the answers a set holds ([`ThreadTable`]).
const SETS: usize = 64;
const WAYS: usize = 4;

/// A worker thread's answers for the search pool's slots (the module docs, "The cache"): by
/// content, [`SETS`] sets of [`WAYS`] answers, a key's set from its plain fields
/// ([`Key::set`]), an answer found by the whole key.
struct ThreadTable {
    /// `SETS * WAYS` answers, a set's side by side.
    ways: Vec<Option<Cached>>,
    /// Per set: the way the next answer without a free one takes.
    victim: [u8; SETS],
}

thread_local! {
    /// The search pool's answers: one table per worker thread, boxed on the thread's first use
    /// (the thread-local itself stays a pointer, as `paths::THREAD_PATHS` does: the extension
    /// module is `dlopen`ed, and glibc's static TLS reserve has no room for it).
    static THREAD_TABLE: std::cell::RefCell<Option<Box<ThreadTable>>> =
        const { std::cell::RefCell::new(None) };
}

impl Key {
    /// The set of a thread's table this key's answer lives in: from the key's plain fields
    /// (not the AI fields, which have no hash, nor the belief: keys that differ only there
    /// share a set and are told apart by the whole key).
    fn set(&self) -> usize {
        use crate::derive::{K1, finalize, mix};
        let held = self.held.map_or(u64::MAX, |h| {
            h.next_move as u8 as u64
                | (h.intent.index() as u64) << 8
                | (h.is_multi_damage as u64) << 16
                | u64::from(h.multiplier as u32) << 20
                | u64::from(h.base_damage as u32) << 32
        });
        let small = self.id as u64
            | (self.dome as u64) << 8
            | (self.shown_under_dome as u64) << 9
            | (self.half_dead as u64) << 10
            | (self.escape_next as u64) << 11
            | u64::from(self.hist_len) << 12
            | u64::from(self.hist[0] as u8) << 16
            | u64::from(self.hist[1] as u8) << 24
            | u64::from(self.hist[2] as u8) << 32
            | u64::from(self.list_pos) << 40
            | u64::from(self.list_len & 0xff) << 56;
        let mut h = mix(K1, small);
        h = mix(h, held);
        h = mix(h, self.roster ^ u64::from(self.ascension as u32));
        h = mix(h, self.player ^ self.own_powers.rotate_left(17));
        h = mix(
            h,
            u64::from(self.hp.0 as u32) | u64::from(self.hp.1 as u32) << 32,
        );
        finalize(h) as usize % SETS
    }
}

/// Every eighth answer from a cache is checked against a fresh one in a build with debug
/// assertions (the `opt` profile every test and campaign runs): a key that misses an input of
/// `P(next)` fails here.
fn check_kept(
    g: &mut Game,
    m: MonRef,
    shown_under_dome: bool,
    key: &Key,
    kept: &MoveDist,
    nth: u64,
) {
    if cfg!(debug_assertions) && nth.is_multiple_of(8) {
        let mut fresh = MoveDist::new();
        compute_next(g, m, shown_under_dome, &mut fresh);
        assert!(
            fresh == *kept,
            "the intents cache kept {kept:?} for a monster whose P(next) is {fresh:?}: its key \
             misses an input ({key:?})"
        );
    }
}

/// The cache of each monster's `P(next)` (the module docs, "The cache"). An env's own: the
/// episode's state, one slot a monster, cleared at the episode's start and copied with it. A
/// search-pool slot's ([`IntentsCache::use_thread_table`]): nothing of its own, the worker
/// thread's table.
#[derive(Clone, Debug)]
pub struct IntentsCache {
    /// Only live envs own a table. A search slot uses the thread's table
    /// and needs no space of its own for these distributions.
    slots: Option<Box<[Option<Cached>; MAX_MONSTERS]>>,
    /// The slot a monster without one takes when all are taken.
    victim: u8,
    /// Lookups answered from the cache, and lookups that computed (the cost's report; they
    /// change nothing).
    pub hits: u64,
    pub misses: u64,
}

impl Default for IntentsCache {
    fn default() -> Self {
        IntentsCache {
            slots: Some(Box::default()),
            victim: 0,
            hits: 0,
            misses: 0,
        }
    }
}

impl IntentsCache {
    /// Forgets every monster (an episode's start).
    pub fn clear(&mut self) {
        if let Some(slots) = self.slots.as_mut() {
            slots.fill(None);
        }
        self.victim = 0;
    }

    /// A search-pool slot's cache: the answers of the worker thread's table, shared by the
    /// thread's leaves by content (a leaf past END TURN holds a monster state its root never
    /// held, and its siblings mostly hold the same), nothing copied with an episode.
    pub fn use_thread_table(&mut self) {
        self.slots = None;
        self.victim = 0;
    }

    /// The cached answers of `src` (an episode's copy); a search-pool slot takes none.
    pub fn copy_from(&mut self, src: &IntentsCache) {
        if let Some(slots) = self.slots.as_mut() {
            if let Some(from) = src.slots.as_ref() {
                slots.clone_from(from);
            } else {
                slots.fill(None);
            }
            self.victim = src.victim;
        }
    }

    /// `P(next)` of monster `m` (list index `k`), whose NOW is `now`, into `out`: the cached
    /// answer when its key is the monster's as it stands, else computed and kept.
    #[allow(clippy::too_many_arguments)]
    fn next_into(
        &mut self,
        g: &mut Game,
        m: MonRef,
        k: usize,
        now: &MoveDist,
        dome: bool,
        shown_under_dome: bool,
        out: &mut MoveDist,
    ) {
        let key = Key::of(g, k, now, dome, shown_under_dome);
        let Some(slots) = self.slots.as_mut() else {
            let hit = THREAD_TABLE.with(|t| {
                let mut t = t.borrow_mut();
                let t = t.get_or_insert_with(|| {
                    Box::new(ThreadTable {
                        ways: (0..SETS * WAYS).map(|_| None).collect(),
                        victim: [0; SETS],
                    })
                });
                let set = key.set();
                let ways = &mut t.ways[set * WAYS..(set + 1) * WAYS];
                if let Some(c) = ways.iter().flatten().find(|c| c.key == key) {
                    out.clone_from(&c.next);
                    return true;
                }
                compute_next(g, m, shown_under_dome, out);
                let w = match ways.iter().position(Option::is_none) {
                    Some(w) => w,
                    None => {
                        let w = t.victim[set] as usize % WAYS;
                        t.victim[set] = (w as u8 + 1) % WAYS as u8;
                        w
                    }
                };
                let c = ways[w].get_or_insert_with(|| Cached {
                    m,
                    key: key.clone(),
                    next: MoveDist::new(),
                });
                c.m = m;
                c.key.clone_from(&key);
                c.next.clone_from(out);
                false
            });
            if hit {
                self.hits += 1;
                stats::count(true);
                check_kept(g, m, shown_under_dome, &key, out, self.hits);
            } else {
                self.misses += 1;
                stats::count(false);
            }
            return;
        };
        let found = slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|c| c.m == m));
        let i = match found {
            Some(i) if slots[i].as_ref().is_some_and(|c| c.key == key) => {
                self.hits += 1;
                stats::count(true);
                out.clone_from(&slots[i].as_ref().expect("found").next);
                check_kept(g, m, shown_under_dome, &key, out, self.hits);
                return;
            }
            Some(i) => i,
            // A free slot, else the slot of a monster that is gone (a fight that keeps spawning:
            // its dead stay listed), else the next in turn.
            None => {
                let gone = |c: &Cached| {
                    !g.mons
                        .list
                        .iter()
                        .any(|x| x.r == c.m && !x.c.is_dead && !x.escaped)
                };
                match slots.iter().position(|s| s.as_ref().is_none_or(&gone)) {
                    Some(i) => i,
                    None => {
                        let i = self.victim as usize % MAX_MONSTERS;
                        self.victim = (i as u8 + 1) % MAX_MONSTERS as u8;
                        i
                    }
                }
            }
        };
        self.misses += 1;
        stats::count(false);
        compute_next(g, m, shown_under_dome, out);
        let c = slots[i].get_or_insert_with(|| Cached {
            m,
            key: key.clone(),
            next: MoveDist::new(),
        });
        c.m = m;
        c.key = key;
        c.next.clone_from(out);
    }
}

/// `P(next)` of monster `m` into `out`: `move_dist::next`, or under the research switch the
/// distribution of the move after the true one.
fn compute_next(g: &mut Game, m: MonRef, shown_under_dome: bool, out: &mut MoveDist) {
    match g.mons.get(m).move_ {
        Some(mv) if shown_under_dome => move_dist::after_dist(g, m, &mv, out),
        _ => {
            move_dist::next(g, m, out);
        }
    }
}

/// The cache's lookups over the whole process, for `sts-stepbench`'s profile (the cargo feature
/// `prof`; without it nothing is counted and the calls compile to nothing).
pub mod stats {
    #[cfg(feature = "prof")]
    use std::sync::atomic::{AtomicU64, Ordering};
    #[cfg(feature = "prof")]
    static HITS: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "prof")]
    static MISSES: AtomicU64 = AtomicU64::new(0);

    #[cfg(feature = "prof")]
    pub(super) fn count(hit: bool) {
        if hit { &HITS } else { &MISSES }.fetch_add(1, Ordering::Relaxed);
    }
    #[cfg(not(feature = "prof"))]
    #[inline(always)]
    pub(super) fn count(_hit: bool) {}

    /// `(hits, misses)` since the process started (zeros without the feature).
    pub fn snapshot() -> (u64, u64) {
        #[cfg(feature = "prof")]
        return (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed));
        #[cfg(not(feature = "prof"))]
        (0, 0)
    }
}

/// [`write`] with every `P(next)` computed now, no cache read or written: the reference the
/// tests compare the env's cached table with.
pub fn write_fresh(g: &mut Game, dome_intents_shown: bool, obs: &mut ObsRow<'_>) {
    write_with(g, dome_intents_shown, None, obs);
}

/// One (monster, when) group of rows from the distribution `d`, as [`write`] writes it: the
/// rows from `*row` on in `table` (at most [`INTENT_CAP`], the most likely, in the table's
/// order), and the group's part of the sums over every outcome: `(sum of p x dmg x hits, the
/// largest dmg x hits)`. For the tests of the cap (no real distribution holds more outcomes
/// than the cap).
pub fn write_group(
    g: &Game,
    m: MonRef,
    monster_row: usize,
    when: i16,
    d: &MoveDist,
    table: &mut [i16],
    row: &mut usize,
) -> (f64, i32) {
    let blank = Entry::BLANK;
    let mut e = [blank; MOVE_DIST_CAP];
    let n = entries(g, m, d, None, &mut e);
    let s = put_group(
        g,
        m,
        g.mons.get(m).id,
        monster_row,
        when,
        &e[..n],
        table,
        row,
    );
    (s.exp, s.max)
}

/// One listed monster's NOW distribution as the table reads it, into `now`: `None` for a
/// monster that writes no rows on NOW's account (the module docs: an unaudited class, a move
/// the engine cannot name as the player knows it, an inexact distribution); else its rolled
/// attack while the player has not seen the amount ([`Unseen`]), for [`entries`]. `dome` is
/// `move_dist::hides_intents(g)`.
fn now_of(
    g: &Game,
    k: usize,
    dome: bool,
    dome_intents_shown: bool,
    now: &mut MoveDist,
) -> Option<Option<Unseen>> {
    let shown_under_dome = dome_intents_shown && dome;
    // Whether the monsters' intents are on screen.
    let on_screen = !dome || dome_intents_shown;
    let mo = &g.mons.list[k];
    let (m, id, held, seen) = (mo.r, mo.id, mo.move_, mo.know.rolled_seen);
    if !monsters::move_dist_audited(id) {
        return None;
    }
    // The class's rolled attack while the player has not seen its number (the module docs):
    // the midpoint, or while its intent is on screen the screen's own number (read from
    // the screen, never computed from the amount: public by construction. At a decision
    // the screen is fresh, so it is the number the amount displays now; the tests'
    // independent computation holds the two equal, `sts_intents.rs`).
    let unseen = monsters::rolled_damage(g, id).filter(|_| !seen).map(|r| {
        let drawn = on_screen && held.is_some_and(|h| h.next_move == r.mv && attacks(h.intent));
        Unseen {
            mv: r.mv,
            mid: r.midpoint(),
            shown: drawn.then_some(mo.intent_dmg),
        }
    });
    let src = if shown_under_dome {
        // The research switch: the move as it would be on screen without Dome.
        match held {
            Some(mv) => {
                now.clear();
                now.add(mv, 1.0, &g.mons.list[k].ai);
                NowSource::Shown
            }
            None => NowSource::None,
        }
    } else {
        move_dist::now(g, m, now)
    };
    if !matches!(src, NowSource::Shown | NowSource::Belief) || now.inexact {
        return None;
    }
    Some(unseen)
}

/// The most damage the monsters' current moves can display against the player, as the player
/// knows them: the sum over the living monsters of the largest `dmg x hits` among the outcomes
/// of each one's NOW distribution (a point mass on the shown move; under Runic Dome the
/// belief), each `dmg` the number the move would display now (`displayed_damage`: the
/// monster's Strength and Weak, the player's Vulnerable, stance and Intangible, as the intent
/// draws it; not what Block, Buffer, Torii or Tungsten Rod then take off, and nothing that is
/// not a monster's attack: Beat of Death, a Burn in the hand). It is `scalars.incoming_max`
/// computed without the table (`tests/it/sts_invincible_cap.rs` holds the two equal), except
/// that it is `None`, where the scalar leaves a monster out, when any living monster's part is
/// not known (the cases of [`now_of`]; more rows than the table lists) and out of combat; and
/// that it does not ask for an exact `P(next)`, which it does not read. A function of the
/// public state alone, as the table's NOW rows are. For the env's play cap after a spent
/// Invincible (`EnvConfig::invincible_turn_plays`).
pub fn incoming_now_max(g: &Game, dome_intents_shown: bool) -> Option<i32> {
    if g.room.phase != RoomPhase::Combat || g.player.c.is_dead {
        return None;
    }
    let rows = PublicView::new(g).monster_rows();
    if rows.overflow > 0 {
        return None;
    }
    let dome = move_dist::hides_intents(g);
    let mut now = MoveDist::new();
    let mut e = [Entry::BLANK; MOVE_DIST_CAP];
    let mut max = 0i32;
    for r in 0..rows.n {
        let k = rows.idx[r];
        let mo = &g.mons.list[k];
        if mo.c.is_dying || mo.c.is_dead || mo.c.is_escaping {
            continue;
        }
        let unseen = now_of(g, k, dome, dome_intents_shown, &mut now)?;
        let n = entries(g, mo.r, &now, unseen, &mut e);
        let group = e[..n]
            .iter()
            .map(|e| e.dmg.saturating_mul(e.hits))
            .max()
            .unwrap_or(0);
        max = max.saturating_add(group.max(0));
    }
    Some(max)
}

/// Writes `obs.intents` and `scalars` 66-69 for the game as it stands (the module docs), each
/// monster's `P(next)` from `cache` where its key stands. The
/// row's `intents` table and those four scalars must be zero on entry (the encoder zeroed the
/// row); out of combat, and with the player dead, they stay zero. `dome_intents_shown` is the
/// research-only [`super::StsConfig::dome_intents_shown`]: under Runic Dome NOW is then the
/// true move, one row, and NEXT the move after it, as without Dome. The game is the same after
/// the call as before it.
pub fn write(
    g: &mut Game,
    dome_intents_shown: bool,
    cache: &mut IntentsCache,
    obs: &mut ObsRow<'_>,
) {
    write_with(g, dome_intents_shown, Some(cache), obs);
}

fn write_with(
    g: &mut Game,
    dome_intents_shown: bool,
    mut cache: Option<&mut IntentsCache>,
    obs: &mut ObsRow<'_>,
) {
    if g.room.phase != RoomPhase::Combat || g.player.c.is_dead {
        return;
    }
    let rows = PublicView::new(g).monster_rows();
    let dome = move_dist::hides_intents(g);
    let shown_under_dome = dome_intents_shown && dome;
    let (mut now, mut next) = (MoveDist::new(), MoveDist::new());
    let (mut e_now, mut e_next) = ([Entry::BLANK; MOVE_DIST_CAP], [Entry::BLANK; MOVE_DIST_CAP]);
    let mut row = 0usize;
    let (mut s_now, mut s_next) = (Sums::default(), Sums::default());
    for r in 0..rows.n {
        let k = rows.idx[r];
        let mo = &g.mons.list[k];
        if mo.c.is_dying || mo.c.is_dead || mo.c.is_escaping {
            continue;
        }
        let (m, id) = (mo.r, mo.id);
        let Some(unseen) = now_of(g, k, dome, dome_intents_shown, &mut now) else {
            continue;
        };
        match cache.as_deref_mut() {
            Some(c) => c.next_into(g, m, k, &now, dome, shown_under_dome, &mut next),
            None => compute_next(g, m, shown_under_dome, &mut next),
        }
        if next.inexact {
            continue;
        }
        let n_now = entries(g, m, &now, unseen, &mut e_now);
        let n_next = entries(g, m, &next, unseen, &mut e_next);
        let a = put_group(
            g,
            m,
            id,
            r,
            INTENT_WHEN_NOW,
            &e_now[..n_now],
            obs.intents,
            &mut row,
        );
        let b = put_group(
            g,
            m,
            id,
            r,
            INTENT_WHEN_NEXT,
            &e_next[..n_next],
            obs.intents,
            &mut row,
        );
        s_now.exp += a.exp;
        s_now.max = s_now.max.saturating_add(a.max);
        s_next.exp += b.exp;
        s_next.max = s_next.max.saturating_add(b.max);
    }
    let round = |x: f64| x.round().clamp(0.0, i32::MAX as f64) as i32;
    obs.scalars[sc::INCOMING_EXP] = round(s_now.exp);
    obs.scalars[sc::INCOMING_MAX] = s_now.max;
    obs.scalars[sc::INCOMING_NEXT_EXP] = round(s_next.exp);
    obs.scalars[sc::INCOMING_NEXT_MAX] = s_next.max;
}
