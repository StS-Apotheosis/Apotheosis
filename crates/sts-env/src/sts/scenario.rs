//! Scenario files for [`Sampler::File`](super::Sampler::File) (`sts.sampler = "file"`): combats
//! written as data, one per line, loaded once into a compact table that every env slot shares
//! (docs/research/2026-10-01-scenario-sampler-handoff.md; the log tool writes them).
//!
//! **Format v1.** NDJSON, UTF-8: one JSON object per line, each ending in `\n` (blank lines are
//! skipped; a missing newline after the last line is accepted). Each line has exactly these keys:
//! - `"v"`: the integer 1;
//! - `"spec"`: a CombatSpec (docs/contracts/protocol.md §4.5), read by the engine's strict JSON
//!   parser (`canonical::json::parse`: integers only, a duplicate key refused) and
//!   `CombatSpec::from_json` (unknown fields refused);
//! - `"meta"` (optional): an object, the tool's metadata (run key, floor, split, provenance,
//!   perturbations); any JSON inside (floats too), not read here.
//!
//! Any other key, and a key given twice, is refused. Any JSON layout is read (the tool writes
//! sorted keys and no whitespace).
//!
//! **Refusals.** A file is refused as a whole at its first bad line, with the 1-based line number
//! (blank lines counted) and the reason ([`Refusal`], whose `kind` names its class). A line is bad
//! when it is not JSON or not an object; has a key other than `v`, `spec` and `meta`, or one of
//! them twice; has `v` other than 1 or a `meta` that is not an object; its spec is not strict JSON
//! or does not parse, or `CombatSpec::validate` refuses it (checked with the file's own
//! seed, so a trial-name seed is refused); its deck holds more than [`MAX_SPEC_DECK`] cards or a
//! card with more than [`MAX_DECK_UPGRADES`] upgrades, it has more than [`MAX_SPEC_RELICS`] relics
//! or more than [`MAX_POTIONS`] potion slots (what the env addresses); under a content mask,
//! `ContentMask::spec_refusal` refuses it; or a field is outside the table's packed range: **a
//! deck entry's `misc` must be 0** (no card in scope uses it), **a relic's `counter` must fit
//! an `i16`** (`-32768..=32767`; the game's counters are small), and **a relic holding a bottled
//! card (`card`) has no `counter`** (the card's deck index is stored in the counter's place;
//! Bottled Flame, Lightning and Tornado never set one). A file with no scenario is refused.
//!
//! **Playing a row.** The env sets the spec's seed to the episode seed and uses every other field
//! as written: act, floor, room, encounter, HP, max HP, gold, energy, hand size, the deck in
//! order, the relics with their counter, used_up and grayscale, the slots and their potions, the
//! RNG counters, the blizzard fields and the level. Nothing is added: no ascension effect, no
//! relic dealing (`equip_relic`), the file's room. The row an episode plays is
//! [`super::sampler::scenario_row`]. A row may be of any act the spec allows (1 to
//! `spec::MAX_ACT`, M5): a combat episode plays it as a `combat_end` fight at that act, an act or
//! run episode enters it on that act's map by the node rule (`super::act`).
//!
//! **Final-act rows** (track HL-ENG; protocol.md §4.5 `final_act` and the rest site): a row's spec
//! may carry `final_act` (the keys held at the row's start, in a run with the final act on) and
//! be an Act-4 row at TheEnding's rest site (`room` "rest", floor 52 or 53, no encounter, the three
//! keys). Each row is checked as the env can play it ([`validate_row`]): a rest-site row as the
//! act start it only plays as, any other row as written with its `final_act` apart (only an act
//! start carries one: a combat episode, and any episode with `StsConfig::final_act` off, drops
//! it), and an Act-4 row's keys must be the three. The table stores the keys in the row's params
//! ([`RowKinds`] counts such rows for `StsConfig::validate`: under `final_act` every row must
//! carry it unless every episode starts at Neow; rest-site rows need `final_act`; Act-4 fight rows
//! play only as combats). A table without final-act rows has the digest it had before.
//!
//! **The table.** Per scenario one [`Row`] (28 bytes: HP, max HP, gold, the potion of each slot,
//! the deck and relic counts, an offset into `words`, an index into `params`); its cards and
//! relics packed one `u32` each in `words` (a card: id and upgrades; a relic: id, which optional
//! fields are set and their values, the counter or the bottled card's deck index); the rest of
//! the spec (act, floor, room,
//! encounter, level, energy, hand size, slots, RNG counters, blizzard fields) deduplicated in
//! `params`. A typical Act-1 row (15 cards, 3 relics) takes 28 + 18 × 4 = 100 bytes. The file's
//! seeds and metadata are not kept. [`ScenarioTable::fill`] writes a row into a spec without
//! allocating once the spec has the capacity the table's maxima give.
//!
//! **Loading** ([`Scenarios::load`]) reads the file in 32 MiB blocks and parses each block on up
//! to 16 threads. One table per file is shared in a process: a load returns the table a live
//! config already holds for the same file (same canonical path, size, mtime, inode and ctime), so
//! `export_episode` next to a VecEnv does not read it again. Two tables are equal when their
//! content digests (rows, cards, relics, params) are: `StsConfig`'s `PartialEq` stays O(1).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Read;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use sts_engine::canonical::json;
use sts_engine::content::ContentMask;
use sts_engine::game::Stop;
use sts_engine::generated::enums::PlayerClass;
use sts_engine::generated::ids::{CardId, EncounterId, PotionId, RelicId};
use sts_engine::spec::{CombatSpec, DeckEntry, FinalActKeys, RelicEntry, SpecRoom};

use super::{MAX_DECK_UPGRADES, MAX_SPEC_DECK, MAX_SPEC_RELICS};
use crate::layout::MAX_POTIONS;
use crate::seed::splitmix64;

/// The scenario format version (`"v"`).
pub const FORMAT_VERSION: i64 = 1;

/// The most rows a table holds: `ep_stats.scenario` is the row plus one, an `i32`.
pub const MAX_ROWS: usize = i32::MAX as usize - 1;

/// The range of a relic's `counter` the table stores (an `i16`).
pub const RELIC_COUNTER_RANGE: (i32, i32) = (i16::MIN as i32, i16::MAX as i32);

/// The floors an Act-1 spec may name in any room (`CombatSpec::validate`, protocol.md §4.5:
/// `1..=15`; pinned by a test). A later act's are its own 15 rows,
/// `spec::first_floor(act)..=spec::first_floor(act) + 14` (18-32, 35-49).
pub const SPEC_FLOORS: (i32, i32) = (1, 15);

/// The floor an Act-1 spec may also name when its room is `"boss"`: Act 1's boss is on floor 16
/// in a run (`CombatSpec::validate`, protocol.md §4.5; pinned by a test). A later act's is
/// `spec::boss_floor(act)` (33, 50).
pub const SPEC_BOSS_FLOOR: i32 = 16;

/// Bytes read per block when loading.
const BLOCK: usize = 32 << 20;
/// Longest line accepted (a 64-card deck with every relic is a few kilobytes).
const MAX_LINE: usize = 64 << 20;
/// Most threads a load parses on.
const MAX_LOAD_THREADS: usize = 16;

// A card: bits 0..10 the `CardId` index, 10..32 the upgrades.
const CARD_ID_BITS: u32 = 10;
const CARD_ID_MASK: u32 = (1 << CARD_ID_BITS) - 1;
const _: () = assert!(CardId::COUNT <= 1 << CARD_ID_BITS);
const _: () = assert!(MAX_DECK_UPGRADES as u32 <= u32::MAX >> CARD_ID_BITS);

// A relic: bits 0..8 the `RelicId` index, then which optional fields are set and their values,
// bits 16..32 the counter as an `i16`, or with `R_CARD` the bottled card's deck index (never both:
// `parse_line` refuses a relic with a card and a counter).
const _: () = assert!(RelicId::COUNT <= 256);
const RELIC_ID_MASK: u32 = 0xff;
const R_COUNTER: u32 = 1 << 8;
const R_USED_UP: u32 = 1 << 9;
const R_USED_UP_TRUE: u32 = 1 << 10;
const R_GRAYSCALE: u32 = 1 << 11;
const R_GRAYSCALE_TRUE: u32 = 1 << 12;
const R_CARD: u32 = 1 << 13;
const _: () = assert!(MAX_SPEC_DECK <= u16::MAX as usize);

// A potion slot in a row: 0 empty, else the `PotionId` index plus one.
const _: () = assert!(PotionId::COUNT < 255);
const _: () = assert!(MAX_SPEC_DECK <= u8::MAX as usize);
const _: () = assert!(MAX_SPEC_RELICS <= u8::MAX as usize);

const ROOMS: [SpecRoom; 4] = [
    SpecRoom::Monster,
    SpecRoom::Elite,
    SpecRoom::Boss,
    SpecRoom::Rest,
];

// A row's final act (HL-ENG) in [`Params::final_act`]: 0 off, else `FA_ON` and the keys.
const FA_ON: u8 = 1;
const FA_RUBY: u8 = 1 << 1;
const FA_EMERALD: u8 = 1 << 2;
const FA_SAPPHIRE: u8 = 1 << 3;

/// The tag of a [`Params`] word that holds the row's class (another class than the Ironclad), so
/// the digest never reads it as the final-act word (a `u8`) that may precede it.
const CHARACTER_WORD: u32 = 0x4300_0000;

fn pack_final_act(k: Option<FinalActKeys>) -> u8 {
    k.map_or(0, |k| {
        FA_ON
            | if k.ruby { FA_RUBY } else { 0 }
            | if k.emerald { FA_EMERALD } else { 0 }
            | if k.sapphire { FA_SAPPHIRE } else { 0 }
    })
}

fn unpack_final_act(b: u8) -> Option<FinalActKeys> {
    (b & FA_ON != 0).then_some(FinalActKeys {
        ruby: b & FA_RUBY != 0,
        emerald: b & FA_EMERALD != 0,
        sapphire: b & FA_SAPPHIRE != 0,
    })
}

fn room_code(r: SpecRoom) -> u8 {
    ROOMS.iter().position(|&x| x == r).expect("a spec room") as u8
}

fn pack_card(d: &DeckEntry) -> u32 {
    d.id.index() as u32 | ((d.upgrades as u32) << CARD_ID_BITS)
}

fn unpack_card(w: u32) -> DeckEntry {
    DeckEntry {
        id: CardId::from_index((w & CARD_ID_MASK) as usize).expect("a packed card id"),
        upgrades: (w >> CARD_ID_BITS) as i32,
        misc: 0,
    }
}

fn pack_relic(r: &RelicEntry) -> u32 {
    let mut w = r.id.index() as u32;
    if let Some(c) = r.counter {
        w |= R_COUNTER | ((c as i16 as u16 as u32) << 16);
    }
    if let Some(u) = r.used_up {
        w |= R_USED_UP | if u { R_USED_UP_TRUE } else { 0 };
    }
    if let Some(g) = r.grayscale {
        w |= R_GRAYSCALE | if g { R_GRAYSCALE_TRUE } else { 0 };
    }
    if let Some(c) = r.card {
        debug_assert!(r.counter.is_none() && (0..=u16::MAX as i32).contains(&c));
        w |= R_CARD | ((c as u32) << 16);
    }
    w
}

fn unpack_relic(w: u32) -> RelicEntry {
    RelicEntry {
        id: RelicId::from_index((w & RELIC_ID_MASK) as usize).expect("a packed relic id"),
        counter: (w & R_COUNTER != 0).then_some((w >> 16) as u16 as i16 as i32),
        used_up: (w & R_USED_UP != 0).then_some(w & R_USED_UP_TRUE != 0),
        grayscale: (w & R_GRAYSCALE != 0).then_some(w & R_GRAYSCALE_TRUE != 0),
        card: (w & R_CARD != 0).then_some((w >> 16) as i32),
    }
}

/// The fields of a spec that few scenarios differ in, deduplicated in [`ScenarioTable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Params {
    act: i32,
    floor: i32,
    room: u8,
    encounter: u16,
    potion_slots: u8,
    energy_master: i32,
    master_hand_size: i32,
    ascension: i32,
    rng_counters: [i32; 7],
    card_blizz_randomizer: i32,
    blizzard_potion_mod: i32,
    /// The row's `final_act` (HL-ENG; [`pack_final_act`]): 0 for every row without it.
    final_act: u8,
    /// The row's `character` (the multi-character port's step S9): the `PlayerClass` index, 0
    /// (the Ironclad) for every row without it.
    character: u8,
}

impl Params {
    fn of(s: &CombatSpec) -> Params {
        Params {
            act: s.act,
            floor: s.floor,
            room: room_code(s.room),
            encounter: s.encounter.index() as u16,
            potion_slots: s.potion_slots as u8,
            energy_master: s.energy_master,
            master_hand_size: s.master_hand_size,
            ascension: s.ascension,
            rng_counters: s.rng_counters,
            card_blizz_randomizer: s.card_blizz_randomizer,
            blizzard_potion_mod: s.blizzard_potion_mod,
            final_act: pack_final_act(s.final_act),
            character: s.character as u8,
        }
    }

    fn words(&self) -> impl Iterator<Item = u32> + '_ {
        [
            self.act as u32,
            self.floor as u32,
            self.room as u32 | ((self.encounter as u32) << 8) | ((self.potion_slots as u32) << 24),
            self.energy_master as u32,
            self.master_hand_size as u32,
            self.ascension as u32,
            self.card_blizz_randomizer as u32,
            self.blizzard_potion_mod as u32,
        ]
        .into_iter()
        .chain(self.rng_counters.iter().map(|&c| c as u32))
        // Only when set, so a table without final-act rows keeps its digest.
        .chain((self.final_act != 0).then_some(self.final_act as u32))
        // Only for another class, tagged (`CHARACTER_WORD`), so a table of Ironclad rows keeps
        // its digest and no class word reads as a final-act word.
        .chain((self.character != 0).then_some(CHARACTER_WORD | self.character as u32))
    }
}

/// One scenario's header (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    /// The row's first card in `words`; its relics follow its cards.
    off: u32,
    /// Its [`Params`].
    params: u32,
    hp: i32,
    max_hp: i32,
    gold: i32,
    deck: u8,
    relics: u8,
    /// Per slot: 0 empty, else the potion's index plus one (slots past `potion_slots` are 0).
    potions: [u8; MAX_POTIONS],
}

/// The content ids a table uses (a content mask that allows them all refuses no row).
#[derive(Clone)]
struct Used {
    encounters: [bool; EncounterId::COUNT],
    cards: [bool; CardId::COUNT],
    relics: [bool; RelicId::COUNT],
    potions: [bool; PotionId::COUNT],
}

impl Default for Used {
    fn default() -> Used {
        Used {
            encounters: [false; EncounterId::COUNT],
            cards: [false; CardId::COUNT],
            relics: [false; RelicId::COUNT],
            potions: [false; PotionId::COUNT],
        }
    }
}

impl Used {
    fn add(&mut self, s: &CombatSpec) {
        // A rest row (HL-ENG) holds no encounter (`spec_refusal` reads none).
        if s.room.has_fight() {
            self.encounters[s.encounter.index()] = true;
        }
        for d in &s.deck {
            self.cards[d.id.index()] = true;
        }
        for r in &s.relics {
            self.relics[r.id.index()] = true;
        }
        for p in s.potions.iter().flatten() {
            self.potions[p.index()] = true;
        }
    }

    fn merge(&mut self, o: &Used) {
        fn or<const N: usize>(a: &mut [bool; N], b: &[bool; N]) {
            for (x, y) in a.iter_mut().zip(b) {
                *x |= *y;
            }
        }
        or(&mut self.encounters, &o.encounters);
        or(&mut self.cards, &o.cards);
        or(&mut self.relics, &o.relics);
        or(&mut self.potions, &o.potions);
    }

    /// Whether `m` allows every id used.
    fn allowed_by(&self, m: &ContentMask) -> bool {
        let all = |used: &[bool], on: &dyn Fn(usize) -> bool| {
            used.iter().enumerate().all(|(i, &u)| !u || on(i))
        };
        all(&self.encounters, &|i| {
            m.encounter(EncounterId::from_index(i).unwrap())
        }) && all(&self.cards, &|i| m.card(CardId::from_index(i).unwrap()))
            && all(&self.relics, &|i| m.relic(RelicId::from_index(i).unwrap()))
            && all(&self.potions, &|i| {
                m.potion(PotionId::from_index(i).unwrap())
            })
    }
}

/// Scenarios of part of a file (one parse thread's lines), or of the whole file as it is built.
#[derive(Default)]
struct Part {
    rows: Vec<Row>,
    words: Vec<u32>,
    params: Vec<Params>,
    index: HashMap<Params, u32>,
    /// Each row's line, counted from the part's first line (1-based).
    lines: Vec<u32>,
    /// Lines the part read (blank ones included).
    n_lines: u32,
    used: Used,
    max_deck: usize,
    max_relics: usize,
    max_slots: usize,
    max_act: i32,
    /// [`RowKinds`].
    kinds: RowKinds,
}

/// How many rows of a file carry what only some episodes can play (HL-ENG): a final act, an
/// Act-4 rest site (an act start only), an Act-4 fight (a combat only); and the classes its rows
/// play (the multi-character plumbing: an act start builds Act 1 for its row's class, so
/// `StsConfig::validate` checks the content mask's Act-1 rules for each).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowKinds {
    /// Rows with `final_act`.
    pub final_act: usize,
    /// Act-4 rows at TheEnding's rest site (`room` "rest").
    pub act4_rest: usize,
    /// Act-4 rows of a fight (Shield and Spear, the Heart; `combat_end` rows).
    pub act4_fight: usize,
    /// The classes of the rows (`CombatSpec::character`), bit `PlayerClass as u8`.
    pub classes: u8,
}

impl RowKinds {
    fn add(&mut self, s: &CombatSpec) {
        self.final_act += s.final_act.is_some() as usize;
        self.act4_rest += (s.room == SpecRoom::Rest) as usize;
        self.act4_fight += (s.act == 4 && s.room != SpecRoom::Rest) as usize;
        self.classes |= 1 << s.character as u8;
    }

    fn merge(&mut self, o: RowKinds) {
        self.final_act += o.final_act;
        self.act4_rest += o.act4_rest;
        self.act4_fight += o.act4_fight;
        self.classes |= o.classes;
    }

    /// The classes the rows play, in `PlayerClass::ALL` order.
    pub fn classes(&self) -> impl Iterator<Item = PlayerClass> + '_ {
        PlayerClass::ALL
            .iter()
            .copied()
            .filter(|&c| self.classes & (1 << c as u8) != 0)
    }
}

impl Part {
    fn param_index(&mut self, p: Params) -> u32 {
        let params = &mut self.params;
        *self.index.entry(p).or_insert_with(|| {
            params.push(p);
            (params.len() - 1) as u32
        })
    }

    /// Appends a checked spec (`parse_line`) read at part line `line`.
    fn push(&mut self, s: &CombatSpec, line: u32) {
        let params = self.param_index(Params::of(s));
        let mut potions = [0u8; MAX_POTIONS];
        for (slot, p) in s.potions.iter().enumerate() {
            potions[slot] = p.map_or(0, |p| p.index() as u8 + 1);
        }
        self.rows.push(Row {
            off: self.words.len() as u32,
            params,
            hp: s.hp,
            max_hp: s.max_hp,
            gold: s.gold,
            deck: s.deck.len() as u8,
            relics: s.relics.len() as u8,
            potions,
        });
        self.words.extend(s.deck.iter().map(pack_card));
        self.words.extend(s.relics.iter().map(pack_relic));
        self.lines.push(line);
        self.used.add(s);
        self.max_deck = self.max_deck.max(s.deck.len());
        self.max_relics = self.max_relics.max(s.relics.len());
        self.max_slots = self.max_slots.max(s.potions.len());
        self.max_act = self.max_act.max(s.act);
        self.kinds.add(s);
    }
}

/// A scenario file's table (module docs). Shared through [`Scenarios`].
pub struct ScenarioTable {
    path: PathBuf,
    rows: Vec<Row>,
    words: Vec<u32>,
    params: Vec<Params>,
    /// Each row's line in the file; empty when every row's line is its index plus one (the file
    /// has no blank line).
    lines: Vec<u32>,
    digest: u64,
    max_deck: usize,
    max_relics: usize,
    max_slots: usize,
    max_act: i32,
    kinds: RowKinds,
    used: Box<Used>,
}

/// Why a line is refused: its class (`kind`, a fixed name such as `"duplicate_key"` or
/// `"spec_unsupported"`, for counting) and the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind: &'static str,
    pub message: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn refuse<T>(kind: &'static str, message: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal {
        kind,
        message: message.into(),
    })
}

/// Where a parse failed: the 1-based line (within what was parsed) and why.
type LineError = (u64, Refusal);

/// A line's three keys, as their raw JSON text: `serde` refuses an unknown key and a key given
/// twice; the values are checked by [`parse_line`].
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLine<'a> {
    #[serde(borrow)]
    v: &'a serde_json::value::RawValue,
    #[serde(borrow)]
    spec: &'a serde_json::value::RawValue,
    /// Present (even `null`) or not: a `null` is no object, so it is not read as absent.
    #[serde(borrow, default, deserialize_with = "present")]
    meta: Option<&'a serde_json::value::RawValue>,
}

fn present<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<&'de serde_json::value::RawValue>, D::Error> {
    <&serde_json::value::RawValue as serde::Deserialize>::deserialize(d).map(Some)
}

/// `CombatSpec::validate` on a row as the env can play it (module docs, "Final-act rows"): an
/// Act-4 rest row as the act start it only plays as (`stop` none for the check: the env sets each
/// episode's), any other row as written but for its `final_act`, which only an act start may
/// carry (the env drops it from a combat start), so it is checked apart: an Act-4 row's names the
/// three keys. The spec is left as it came.
fn validate_row(spec: &mut CombatSpec) -> Result<(), sts_engine::spec::SpecError> {
    if spec.room == SpecRoom::Rest {
        let stop = std::mem::replace(&mut spec.stop, Stop::Never);
        let r = spec.validate();
        spec.stop = stop;
        return r;
    }
    let fa = spec.final_act.take();
    let r = spec.validate();
    spec.final_act = fa;
    r?;
    if spec.act == 4 && fa.is_some_and(|k| !k.all()) {
        return Err(sts_engine::spec::SpecError::BadRequest(
            "an Act-4 row's final_act must hold the three keys".to_string(),
        ));
    }
    Ok(())
}

/// One line's spec, checked (module docs, "Refusals").
pub fn parse_line(text: &str, content: Option<&ContentMask>) -> Result<CombatSpec, Refusal> {
    if !text.trim_start().starts_with('{') {
        return refuse("not_object", "a scenario line must be a JSON object");
    }
    let line: RawLine<'_> = match serde_json::from_str(text) {
        Ok(l) => l,
        Err(e) => {
            let m = e.to_string();
            let kind = if m.starts_with("duplicate field") {
                "duplicate_key"
            } else if m.starts_with("unknown field") {
                "unknown_key"
            } else if m.starts_with("missing field") {
                "missing_key"
            } else {
                return refuse("not_json", format!("not JSON: {m}"));
            };
            return refuse(
                kind,
                format!("{m} (a scenario line has \"v\", \"spec\" and \"meta\", once each)"),
            );
        }
    };
    if line.v.get() != FORMAT_VERSION.to_string() {
        return refuse(
            "bad_v",
            format!("\"v\" is {}, not {FORMAT_VERSION}", line.v.get()),
        );
    }
    if line.meta.is_some_and(|m| !m.get().starts_with('{')) {
        return refuse("bad_meta", "\"meta\" must be an object");
    }
    let spec = match json::parse(line.spec.get()) {
        Ok(v) => v,
        Err(e) => return refuse("spec_json", format!("spec: {e}")),
    };
    let spec_error = |e: sts_engine::spec::SpecError| {
        let kind = match e {
            sts_engine::spec::SpecError::BadRequest(_) => "spec_bad_request",
            sts_engine::spec::SpecError::Unsupported(_) => "spec_unsupported",
            sts_engine::spec::SpecError::RefusedSeed(_) => "spec_refused_seed",
        };
        Refusal {
            kind,
            message: format!("spec: {e}"),
        }
    };
    let mut spec = CombatSpec::from_json(&spec).map_err(spec_error)?;
    validate_row(&mut spec).map_err(spec_error)?;
    if spec.deck.len() > MAX_SPEC_DECK {
        return refuse(
            "deck_size",
            format!(
                "the deck has {} cards (the env addresses at most {MAX_SPEC_DECK})",
                spec.deck.len()
            ),
        );
    }
    if spec.relics.len() > MAX_SPEC_RELICS {
        return refuse(
            "relic_count",
            format!(
                "{} relics (the env addresses at most {MAX_SPEC_RELICS})",
                spec.relics.len()
            ),
        );
    }
    if spec.potion_slots as usize > MAX_POTIONS {
        return refuse(
            "potion_slots",
            format!(
                "{} potion slots (the env layout addresses at most {MAX_POTIONS})",
                spec.potion_slots
            ),
        );
    }
    for d in &spec.deck {
        if d.upgrades > MAX_DECK_UPGRADES {
            return refuse(
                "upgrades",
                format!(
                    "card {:?}: {} upgrades (at most {MAX_DECK_UPGRADES})",
                    d.id.java_id(),
                    d.upgrades
                ),
            );
        }
        if d.misc != 0 {
            return refuse(
                "misc",
                format!(
                    "card {:?}: misc {} (the scenario table stores misc 0 only)",
                    d.id.java_id(),
                    d.misc
                ),
            );
        }
    }
    // `survival` (M5) is a test-only episode class, never a training row. (Rows of Acts 2 and 3
    // are stored since M5 track R: the act is a `Params` field.)
    if spec.survival {
        return refuse(
            "survival",
            "survival (a test-only episode, never a training row)".to_string(),
        );
    }
    // A bottled relic's `card` (protocol.md §4.5, 2026-10-06; `validate` checked it names a deck
    // card) is stored in the counter's place (track HL-SC, 2026-10-07).
    if let Some(r) = spec
        .relics
        .iter()
        .find(|r| r.card.is_some() && r.counter.is_some())
    {
        return refuse(
            "bottled_card_counter",
            format!(
                "relic {:?} has a bottled card and a counter (the scenario table stores one)",
                r.id.java_id()
            ),
        );
    }
    let (lo, hi) = RELIC_COUNTER_RANGE;
    if let Some(r) = spec
        .relics
        .iter()
        .find(|r| r.counter.is_some_and(|c| !(lo..=hi).contains(&c)))
    {
        return refuse(
            "relic_counter",
            format!(
                "relic {:?}: counter {} outside the scenario table's {lo}..={hi}",
                r.id.java_id(),
                r.counter.unwrap()
            ),
        );
    }
    if let Some(why) = content.and_then(|m| m.spec_refusal(&spec)) {
        return refuse("content", format!("content: {why}"));
    }
    Ok(spec)
}

/// The lines of `text` (whole lines; the last may lack its newline), numbered from 1, blank ones
/// (only whitespace) left out.
fn lines(text: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut rest = text;
    let mut n = 0u32;
    std::iter::from_fn(move || {
        loop {
            if rest.is_empty() {
                return None;
            }
            let (l, next) = match rest.iter().position(|&b| b == b'\n') {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => (rest, &rest[rest.len()..]),
            };
            rest = next;
            n += 1;
            if !l.iter().all(u8::is_ascii_whitespace) {
                return Some((n, l));
            }
        }
    })
}

/// The number of lines of `text` (whole lines; the last may lack its newline).
fn line_count(text: &[u8]) -> u32 {
    let nl = text.iter().filter(|&&b| b == b'\n').count() as u32;
    nl + (!text.is_empty() && !text.ends_with(b"\n")) as u32
}

/// One line of the file, checked.
fn check_line(l: &[u8], content: Option<&ContentMask>) -> Result<CombatSpec, Refusal> {
    match std::str::from_utf8(l) {
        Ok(s) => parse_line(s, content),
        Err(e) => refuse("not_utf8", format!("not UTF-8: {e}")),
    }
}

/// Parses the lines of `text` into a part; on a bad line, the part so far and the error (its line
/// counted from `text`'s first). The part's `n_lines` is `text`'s line count.
fn parse_part(text: &[u8], content: Option<&ContentMask>) -> (Part, Option<LineError>) {
    let mut p = Part::default();
    for (line, l) in lines(text) {
        match check_line(l, content) {
            Ok(spec) => p.push(&spec, line),
            Err(e) => return (p, Some((line as u64, e))),
        }
    }
    p.n_lines = line_count(text);
    (p, None)
}

/// Refusals per kind: (count, the first ten lines, the message of the first of them).
pub type RefusalsByKind = BTreeMap<&'static str, (u64, Vec<u64>, String)>;

/// What [`ScenarioTable::scan`] found: every line checked, the refusals by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// Lines read, blank ones included.
    pub lines: u64,
    /// Lines that are good scenarios.
    pub good: u64,
    pub refused: RefusalsByKind,
}

impl Scan {
    /// Adds a refusal at file line `line` (lines added in file order).
    fn add(&mut self, line: u64, r: Refusal) {
        let e = self
            .refused
            .entry(r.kind)
            .or_insert_with(|| (0, Vec::new(), r.message));
        e.0 += 1;
        if e.1.len() < 10 {
            e.1.push(line);
        }
    }

    /// Appends `o`, which follows `self` in the file.
    fn append(&mut self, o: Scan) {
        self.lines += o.lines;
        self.good += o.good;
        for (k, (n, ls, first)) in o.refused {
            let e = self
                .refused
                .entry(k)
                .or_insert_with(|| (0, Vec::new(), first));
            e.0 += n;
            let room = 10 - e.1.len().min(10);
            e.1.extend(ls.into_iter().take(room));
        }
    }
}

/// A further check of a good line's spec (`sts-scenarios check` starts it): its refusal, if any.
pub type ExtraCheck<'a> = &'a (dyn Fn(&CombatSpec) -> Option<Refusal> + Sync);

/// Checks every line of `text` (whole lines), numbering from its first line.
fn scan_part(text: &[u8], content: Option<&ContentMask>, extra: ExtraCheck<'_>) -> Scan {
    let mut s = Scan::default();
    for (line, l) in lines(text) {
        match check_line(l, content).map(|spec| extra(&spec)) {
            Ok(None) => s.good += 1,
            Ok(Some(r)) | Err(r) => s.add(line as u64, r),
        }
    }
    s.lines = line_count(text) as u64;
    s
}

/// Splits `text` (whole lines) into at most `k` pieces at line ends.
fn split_lines(text: &[u8], k: usize) -> Vec<&[u8]> {
    let mut out = Vec::with_capacity(k);
    let mut rest = text;
    let target = text.len().div_ceil(k.max(1)).max(1);
    while !rest.is_empty() {
        if out.len() + 1 == k || rest.len() <= target {
            out.push(rest);
            break;
        }
        let cut = match rest[target..].iter().position(|&b| b == b'\n') {
            Some(i) => target + i + 1,
            None => rest.len(),
        };
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    out
}

/// The table under construction: parts appended in file order.
struct Builder {
    whole: Part,
    /// Each row's line, once some row's line is not its index plus one.
    lines: Option<Vec<u32>>,
}

impl Builder {
    fn new() -> Builder {
        Builder {
            whole: Part::default(),
            lines: None,
        }
    }

    /// Appends `p`, whose lines follow the file's first `line0` lines.
    fn absorb(&mut self, p: Part, line0: u64) -> Result<(), String> {
        let w = &mut self.whole;
        let remap: Vec<u32> = p.params.iter().map(|&q| w.param_index(q)).collect();
        let base = w.words.len();
        if base + p.words.len() > u32::MAX as usize {
            return Err(
                "the scenarios hold more than 2^32 cards and relics: split the file".into(),
            );
        }
        if w.rows.len() + p.rows.len() > MAX_ROWS {
            return Err(format!("more than {MAX_ROWS} scenarios: split the file"));
        }
        w.words.extend_from_slice(&p.words);
        for (r, &rel) in p.rows.iter().zip(&p.lines) {
            let line = line0 + rel as u64;
            let line32 = u32::try_from(line).map_err(|_| "more than 2^32 lines".to_string())?;
            let row = w.rows.len();
            match &mut self.lines {
                None if line == row as u64 + 1 => {}
                None => {
                    let mut v: Vec<u32> = (1..=row as u32).collect();
                    v.push(line32);
                    self.lines = Some(v);
                }
                Some(v) => v.push(line32),
            }
            w.rows.push(Row {
                off: r.off + base as u32,
                params: remap[r.params as usize],
                ..*r
            });
        }
        w.used.merge(&p.used);
        w.max_deck = w.max_deck.max(p.max_deck);
        w.max_relics = w.max_relics.max(p.max_relics);
        w.max_slots = w.max_slots.max(p.max_slots);
        w.max_act = w.max_act.max(p.max_act);
        w.kinds.merge(p.kinds);
        Ok(())
    }

    fn finish(self, path: PathBuf) -> Result<ScenarioTable, String> {
        let mut w = self.whole;
        if w.rows.is_empty() {
            return Err(format!("{}: no scenarios", path.display()));
        }
        w.rows.shrink_to_fit();
        w.words.shrink_to_fit();
        w.params.shrink_to_fit();
        let mut lines = self.lines.unwrap_or_default();
        lines.shrink_to_fit();
        let digest = digest(&w.rows, &w.words, &w.params);
        Ok(ScenarioTable {
            path,
            rows: w.rows,
            words: w.words,
            params: w.params,
            lines,
            digest,
            max_deck: w.max_deck,
            max_relics: w.max_relics,
            max_slots: w.max_slots,
            max_act: w.max_act,
            kinds: w.kinds,
            used: Box::new(w.used),
        })
    }
}

/// The content digest: every row (but its offset), card, relic and params entry.
fn digest(rows: &[Row], words: &[u32], params: &[Params]) -> u64 {
    let mut h = 0x7363_656e_6172_696fu64;
    let mut feed = |x: u32| h = splitmix64(h ^ x as u64);
    for n in [rows.len(), words.len(), params.len()] {
        feed(n as u32);
        feed((n as u64 >> 32) as u32);
    }
    for r in rows {
        feed(r.params);
        feed(r.hp as u32);
        feed(r.max_hp as u32);
        feed(r.gold as u32);
        feed(r.deck as u32 | ((r.relics as u32) << 8));
        for p in r.potions {
            feed(p as u32);
        }
    }
    for &w in words {
        feed(w);
    }
    for p in params {
        for x in p.words() {
            feed(x);
        }
    }
    h
}

/// Reads until `buf` is full or the reader ends; the bytes read.
fn read_full(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// The threads a load parses on: the machine's parallelism, at most [`MAX_LOAD_THREADS`].
fn load_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, MAX_LOAD_THREADS)
}

/// Reads `r` (named `path` in messages) in blocks of whole lines, splits each block into up to
/// `threads` pieces at line ends, runs `piece` on them in parallel, and hands each result with
/// the line count before its piece to `take`, in file order. `piece` returns its result and its
/// piece's line count.
fn read_blocks<T: Send>(
    path: &Path,
    mut r: impl Read,
    threads: usize,
    piece: impl Fn(&[u8]) -> (T, u64) + Sync,
    mut take: impl FnMut(T, u64) -> Result<(), String>,
) -> Result<(), String> {
    let mut line0 = 0u64;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let start = buf.len();
        buf.resize(start + BLOCK, 0);
        let n =
            read_full(&mut r, &mut buf[start..]).map_err(|e| format!("{}: {e}", path.display()))?;
        buf.truncate(start + n);
        // `read_full` stops short of the block only at the end of the input.
        let eof = n < BLOCK;
        let cut = if eof {
            buf.len()
        } else {
            match buf.iter().rposition(|&b| b == b'\n') {
                Some(i) => i + 1,
                None if buf.len() > MAX_LINE => {
                    return Err(format!(
                        "{}:{}: a line longer than 64 MiB",
                        path.display(),
                        line0 + 1
                    ));
                }
                None => continue,
            }
        };
        let pieces = if cut < (1 << 20) {
            vec![&buf[..cut]]
        } else {
            split_lines(&buf[..cut], threads.max(1))
        };
        let results: Vec<(T, u64)> = if pieces.len() == 1 {
            vec![piece(pieces[0])]
        } else {
            let piece = &piece;
            std::thread::scope(|s| {
                let hs: Vec<_> = pieces.iter().map(|&p| s.spawn(move || piece(p))).collect();
                hs.into_iter()
                    .map(|h| h.join().expect("a scenario parse thread panicked"))
                    .collect()
            })
        };
        for (t, n) in results {
            take(t, line0)?;
            line0 += n;
        }
        buf.drain(..cut);
        if eof {
            return Ok(());
        }
    }
}

impl ScenarioTable {
    /// Reads and checks a scenario file from `r` (named `path` in messages) on up to `threads`
    /// threads (module docs).
    pub fn read(
        path: &Path,
        r: impl Read,
        content: Option<&ContentMask>,
        threads: usize,
    ) -> Result<ScenarioTable, String> {
        let mut b = Builder::new();
        read_blocks(
            path,
            r,
            threads,
            |text| {
                let (p, err) = parse_part(text, content);
                let n = p.n_lines as u64;
                ((p, err), n)
            },
            |(p, err), line0| {
                if let Some((line, e)) = err {
                    return Err(format!("{}:{}: {e}", path.display(), line0 + line));
                }
                b.absorb(p, line0)
                    .map_err(|e| format!("{}: {e}", path.display()))
            },
        )?;
        b.finish(path.to_path_buf())
    }

    /// Checks every line of a scenario file from `r` (named `path` in messages) on up to
    /// `threads` threads, without building a table: what a refused file holds, every bad line
    /// counted by kind ([`Refusal::kind`]); `extra` checks each good line's spec further. Fails
    /// only when the file cannot be read.
    pub fn scan(
        path: &Path,
        r: impl Read,
        content: Option<&ContentMask>,
        threads: usize,
        extra: ExtraCheck<'_>,
    ) -> Result<Scan, String> {
        let mut all = Scan::default();
        read_blocks(
            path,
            r,
            threads,
            |text| {
                let s = scan_part(text, content, extra);
                let n = s.lines;
                (s, n)
            },
            |mut s, line0| {
                // Renumber the part's lines from the file's first.
                for (_, ls, _) in s.refused.values_mut() {
                    for l in ls.iter_mut() {
                        *l += line0;
                    }
                }
                all.append(s);
                Ok(())
            },
        )?;
        Ok(all)
    }

    /// The number of scenarios.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The file it was read from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The content digest (module docs).
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// The 1-based file line of row `row`.
    pub fn line(&self, row: usize) -> u64 {
        if self.lines.is_empty() {
            row as u64 + 1
        } else {
            self.lines[row] as u64
        }
    }

    /// The most cards, relics and potion slots a row has: the capacity [`Self::fill`] needs.
    pub fn max_deck(&self) -> usize {
        self.max_deck
    }

    pub fn max_relics(&self) -> usize {
        self.max_relics
    }

    pub fn max_potion_slots(&self) -> usize {
        self.max_slots
    }

    /// The latest act a row is of (1 for an Act-1 file).
    pub fn max_act(&self) -> i32 {
        self.max_act
    }

    /// How many rows carry a final act, an Act-4 rest site or an Act-4 fight ([`RowKinds`]).
    pub fn kinds(&self) -> RowKinds {
        self.kinds
    }

    /// The first row that plays another class than `class` (its index and the class it plays),
    /// or `None` when every row plays `class`: O(1) when the rows' classes
    /// ([`RowKinds::classes`]) are `class` alone, a scan of the rows otherwise. What a file
    /// config's `character` asserts (`StsConfig::validate`).
    pub fn first_row_not_of(&self, class: PlayerClass) -> Option<(usize, PlayerClass)> {
        if self.kinds.classes == 1 << class as u8 {
            return None;
        }
        self.rows.iter().enumerate().find_map(|(row, r)| {
            let c = self.params[r.params as usize].character;
            (c != class as u8).then(|| (row, PlayerClass::ALL[c as usize]))
        })
    }

    /// Bytes the table holds on the heap.
    pub fn heap_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Row>()
            + self.words.capacity() * 4
            + self.params.capacity() * size_of::<Params>()
            + self.lines.capacity() * 4
            + size_of::<Used>()
    }

    /// Writes row `row` into `spec`, every field but the seed (module docs); allocation-free when
    /// `spec` has room for [`Self::max_deck`] cards, [`Self::max_relics`] relics and
    /// [`Self::max_potion_slots`] potions.
    pub fn fill(&self, row: usize, spec: &mut CombatSpec) {
        let r = &self.rows[row];
        let p = &self.params[r.params as usize];
        // Every field by name, without `..`: a field added to `CombatSpec` and not written here
        // fails to compile, so a row cannot drop it silently (it played an Ironclad once a spec
        // gained `character`: the multi-character port's audit, F5). The seed is the caller's;
        // `stop`, `node` and `survival` are the template's (a row is a `combat_end` spec without
        // a node, never a survival one: `parse_line`; an act start sets its stop and node).
        let CombatSpec {
            seed: _,
            act,
            floor,
            room,
            encounter,
            hp,
            max_hp,
            gold,
            energy_master,
            master_hand_size,
            deck,
            relics,
            potion_slots,
            potions,
            rng_counters,
            card_blizz_randomizer,
            blizzard_potion_mod,
            ascension,
            stop: _,
            node: _,
            survival: _,
            final_act,
            character,
        } = spec;
        *act = p.act;
        *floor = p.floor;
        *room = ROOMS[p.room as usize];
        *encounter = EncounterId::from_index(p.encounter as usize).expect("a packed encounter id");
        *hp = r.hp;
        *max_hp = r.max_hp;
        *gold = r.gold;
        *energy_master = p.energy_master;
        *master_hand_size = p.master_hand_size;
        let off = r.off as usize;
        let (cards, relic_words) =
            self.words[off..off + r.deck as usize + r.relics as usize].split_at(r.deck as usize);
        deck.clear();
        deck.extend(cards.iter().map(|&w| unpack_card(w)));
        relics.clear();
        relics.extend(relic_words.iter().map(|&w| unpack_relic(w)));
        *potion_slots = p.potion_slots as i32;
        potions.clear();
        potions.extend(r.potions[..p.potion_slots as usize].iter().map(|&b| {
            (b != 0).then(|| PotionId::from_index(b as usize - 1).expect("a packed potion"))
        }));
        *rng_counters = p.rng_counters;
        *card_blizz_randomizer = p.card_blizz_randomizer;
        *blizzard_potion_mod = p.blizzard_potion_mod;
        *ascension = p.ascension;
        *final_act = unpack_final_act(p.final_act);
        *character = PlayerClass::ALL[p.character as usize];
    }

    /// Row `row` as a new spec with seed 0 (allocates).
    pub fn spec(&self, row: usize) -> CombatSpec {
        let mut s = CombatSpec::ironclad_starter(0, EncounterId::Cultist);
        self.fill(row, &mut s);
        s
    }

    /// Why `content` refuses some row (the first, with its line), or `None`: O(ids) when the mask
    /// allows every id the table uses, a scan of the rows otherwise.
    pub fn content_refusal(&self, content: Option<&ContentMask>) -> Option<String> {
        let m = content?;
        if self.used.allowed_by(m) {
            return None;
        }
        let mut spec = self.spec(0);
        for row in 0..self.len() {
            self.fill(row, &mut spec);
            if let Some(why) = m.spec_refusal(&spec) {
                return Some(format!(
                    "{}:{}: content: {why}",
                    self.path.display(),
                    self.line(row)
                ));
            }
        }
        // `Used` records exactly the ids `spec_refusal` reads (the encounter, the deck's cards,
        // the relics, the potions; pinned by `used_ids_are_what_spec_refusal_reads`), so a used id
        // that the mask turns off is in some row.
        unreachable!("a used id is masked off, so some row holds it")
    }
}

/// A shared, read-only [`ScenarioTable`] (the `StsConfig::scenarios` of a file config): cheap
/// to clone, equal when the contents are (the digest), and short in `Debug`.
#[derive(Clone)]
pub struct Scenarios(Arc<ScenarioTable>);

impl Deref for Scenarios {
    type Target = ScenarioTable;
    fn deref(&self) -> &ScenarioTable {
        &self.0
    }
}

impl PartialEq for Scenarios {
    fn eq(&self, o: &Scenarios) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || (self.digest == o.digest && self.len() == o.len())
    }
}

impl Eq for Scenarios {}

impl fmt::Debug for Scenarios {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Scenarios {{ path: {:?}, rows: {}, digest: {:016x} }}",
            self.path,
            self.len(),
            self.digest
        )
    }
}

/// What identifies a file's contents for the shared-table cache.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheKey {
    path: PathBuf,
    len: u64,
    modified: Option<std::time::SystemTime>,
    inode: (u64, u64),
    /// The inode's change time (seconds, nanoseconds): an in-place rewrite at the same size
    /// with the old mtime put back (`cp -p`, `rsync --inplace -t`) still moves it.
    changed: (i64, i64),
}

impl CacheKey {
    fn of(path: &Path) -> Result<CacheKey, String> {
        let canon = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let md = std::fs::metadata(&canon).map_err(|e| format!("{}: {e}", path.display()))?;
        #[cfg(unix)]
        let (inode, changed) = {
            use std::os::unix::fs::MetadataExt;
            ((md.dev(), md.ino()), (md.ctime(), md.ctime_nsec()))
        };
        #[cfg(not(unix))]
        let (inode, changed) = ((0, 0), (0, 0));
        Ok(CacheKey {
            path: canon,
            len: md.len(),
            modified: md.modified().ok(),
            inode,
            changed,
        })
    }
}

/// The tables live configs hold, by file.
static SHARED: Mutex<Vec<(CacheKey, Weak<ScenarioTable>)>> = Mutex::new(Vec::new());

impl Scenarios {
    /// Loads the scenario file at `path`, checking every row (under `content`, the content mask
    /// of the config it is for), or returns the table a live config already holds for the same
    /// file, checked against `content` (module docs).
    pub fn load(path: &Path, content: Option<&ContentMask>) -> Result<Scenarios, String> {
        let key = CacheKey::of(path)?;
        let hit = {
            let shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
            shared
                .iter()
                .find(|(k, _)| *k == key)
                .and_then(|(_, w)| w.upgrade())
        };
        if let Some(t) = hit {
            let t = Scenarios(t);
            return match t.content_refusal(content) {
                Some(why) => Err(why),
                None => Ok(t),
            };
        }
        let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let t = Scenarios(Arc::new(ScenarioTable::read(
            path,
            file,
            content,
            load_threads(),
        )?));
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        shared.retain(|(k, w)| w.strong_count() > 0 && *k != key);
        shared.push((key, Arc::downgrade(&t.0)));
        Ok(t)
    }

    /// A table read from `bytes` (named `name` in messages), not shared (tests).
    pub fn from_bytes(
        name: &str,
        bytes: &[u8],
        content: Option<&ContentMask>,
    ) -> Result<Scenarios, String> {
        Ok(Scenarios(Arc::new(ScenarioTable::read(
            Path::new(name),
            bytes,
            content,
            load_threads(),
        )?)))
    }

    /// Whether two handles hold the same table object.
    pub fn same_table(&self, o: &Scenarios) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sts_engine::spec::MAX_HP_SUPPORTED;

    fn line(spec: &CombatSpec) -> String {
        format!(
            "{{\"meta\":{{\"x\":0.5}},\"spec\":{},\"v\":1}}\n",
            spec.to_json().to_canonical()
        )
    }

    fn sample(seed: i64) -> CombatSpec {
        let mut s = CombatSpec::ironclad_starter(seed, EncounterId::JawWorm);
        s.deck.push(DeckEntry {
            id: CardId::SearingBlow,
            upgrades: MAX_DECK_UPGRADES,
            misc: 0,
        });
        s.relics.push(RelicEntry {
            id: RelicId::PenNib,
            counter: Some(-32768),
            used_up: Some(true),
            grayscale: Some(false),
            card: None,
        });
        s.relics.push(RelicEntry {
            id: RelicId::Nunchaku,
            counter: Some(32767),
            used_up: None,
            grayscale: Some(true),
            card: None,
        });
        // The bottled card's deck index is stored in the counter's place (the Searing Blow above).
        s.relics.push(RelicEntry {
            id: RelicId::BottledFlame,
            counter: None,
            used_up: None,
            grayscale: Some(false),
            card: Some(10),
        });
        s.potion_slots = 5;
        s.potions = vec![
            Some(PotionId::FirePotion),
            None,
            Some(PotionId::BlockPotion),
            None,
            Some(PotionId::StrengthPotion),
        ];
        s.rng_counters = [1, 2, 3, 4, 5, 6, 7];
        s.ascension = 20;
        s.room = SpecRoom::Elite;
        s.max_hp = MAX_HP_SUPPORTED;
        s
    }

    #[test]
    fn rows_round_trip_every_field_but_the_seed() {
        let a = sample(7);
        let mut b = CombatSpec::ironclad_starter(8, EncounterId::Cultist);
        b.floor = 15;
        b.room = SpecRoom::Boss;
        b.encounter = EncounterId::Hexaghost;
        b.potion_slots = 0;
        b.potions.clear();
        let text = format!("{}\n  \n{}{}", line(&a), line(&b), line(&a).trim_end());
        let t = Scenarios::from_bytes("t", text.as_bytes(), None).unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!((t.line(0), t.line(1), t.line(2)), (1, 4, 5));
        for (row, want) in [(0, &a), (1, &b), (2, &a)] {
            let got = t.spec(row);
            assert_eq!(
                got,
                CombatSpec {
                    seed: 0,
                    ..want.clone()
                },
                "row {row}"
            );
        }
        // Params are shared by equal rows.
        assert_eq!(t.params.len(), 2);
        assert_eq!(size_of::<Row>(), 28);
        assert_eq!(
            (t.max_deck(), t.max_relics(), t.max_potion_slots()),
            (11, 4, 5)
        );
        // Fill reuses the spec's buffers.
        let mut s = t.spec(1);
        s.deck.reserve(t.max_deck());
        s.relics.reserve(t.max_relics());
        s.potions.reserve(t.max_potion_slots());
        let caps = (s.deck.as_ptr(), s.relics.as_ptr(), s.potions.as_ptr());
        t.fill(0, &mut s);
        assert_eq!(
            caps,
            (s.deck.as_ptr(), s.relics.as_ptr(), s.potions.as_ptr())
        );
        // Same contents, same digest; a different row, another.
        let u = Scenarios::from_bytes("u", text.as_bytes(), None).unwrap();
        assert!(t == u && !t.same_table(&u));
        let v = Scenarios::from_bytes("v", line(&b).as_bytes(), None).unwrap();
        assert!(t != v);
        assert!(format!("{t:?}").starts_with("Scenarios { path: \"t\", rows: 3, digest: "));
    }

    #[test]
    fn bad_lines_refuse_the_file_with_their_line() {
        let ok = line(&sample(1));
        let starter = CombatSpec::ironclad_starter(1, EncounterId::Cultist);
        let with = |f: &dyn Fn(&mut CombatSpec)| {
            let mut s = starter.clone();
            f(&mut s);
            line(&s)
        };
        let cases: Vec<(String, &str)> = vec![
            ("{\"v\":1".into(), "not JSON"),
            ("[1]".into(), "JSON object"),
            (ok.replace("\"v\":1", "\"v\":2"), "not 1"),
            (ok.replace("\"v\":1", "\"v\":1.0"), "not 1"),
            (ok.replace(",\"v\":1", ""), "missing field `v`"),
            (ok.replace("\"meta\":{\"x\":0.5}", "\"meta\":3"), "meta"),
            (ok.replace("\"meta\":{\"x\":0.5}", "\"meta\":null"), "meta"),
            (ok.replace("\"meta\"", "\"extra\""), "unknown field `extra`"),
            // A key given twice, at the top or in the spec, is refused, whichever value is good.
            (
                ok.replacen("{", "{\"spec\":{\"bogus\":1},", 1),
                "duplicate field `spec`",
            ),
            (ok.replacen("{", "{\"v\":2,", 1), "duplicate field `v`"),
            (
                ok.replace("\"hp\":80", "\"hp\":80,\"hp\":81"),
                "duplicate key \"hp\"",
            ),
            (ok.replace("\"gold\":99", "\"gold\":99.5"), "non-integer"),
            (ok.replace("\"gold\":99", "\"gold\":-1"), "bad_request"),
            (
                ok.replace("\"gold\":99", "\"golden\":99"),
                "unknown spec field",
            ),
            (
                with(&|s| s.encounter = EncounterId::MysteriousSphere),
                "unsupported",
            ),
            (with(&|s| s.seed = 20635678), "refused_seed"),
            (with(&|s| s.floor = 16), "floor 16"),
            (
                with(&|s| {
                    s.deck = vec![s.deck[0]; MAX_SPEC_DECK + 1];
                }),
                "65 cards",
            ),
            (
                with(&|s| {
                    s.deck[0].id = CardId::SearingBlow;
                    s.deck[0].upgrades = MAX_DECK_UPGRADES + 1;
                }),
                "upgrades",
            ),
            (with(&|s| s.deck[0].misc = 3), "misc 3"),
            (
                with(&|s| {
                    s.relics = vec![s.relics[0]; MAX_SPEC_RELICS + 1];
                }),
                "49 relics",
            ),
            (
                with(&|s| {
                    s.potion_slots = 6;
                    s.potions = vec![None; 6];
                }),
                "6 potion slots",
            ),
            (
                with(&|s| s.relics[0].counter = Some(40_000)),
                "counter 40000",
            ),
            // A bottled card and a counter on one relic: the table stores one.
            (
                with(&|s| {
                    s.relics[0].id = RelicId::BottledFlame;
                    s.relics[0].card = Some(0);
                    s.relics[0].counter = Some(1);
                }),
                "has a bottled card and a counter",
            ),
            (
                with(&|s| s.survival = true),
                "survival (a test-only episode",
            ),
        ];
        for (bad, why) in cases {
            // `ok` ends with its newline: the bad line is line 3, after a blank line.
            let text = format!("{ok}\n{bad}\n{ok}");
            let e = match Scenarios::from_bytes("f.ndjson", text.as_bytes(), None) {
                Ok(_) => panic!("accepted: {bad}"),
                Err(e) => e,
            };
            assert!(e.starts_with("f.ndjson:3: ") && e.contains(why), "{e}");
        }
        for empty in [&b""[..], b"\n \n"] {
            let e = Scenarios::from_bytes("f.ndjson", empty, None).unwrap_err();
            assert!(e.contains("no scenarios"), "{e}");
        }
        // A content mask refuses a line that holds an id it turns off, in file order.
        let mut m = ContentMask::all();
        m.set(
            sts_engine::content::Family::Relics,
            RelicId::Nunchaku.index(),
            false,
        );
        let text = format!("{}{ok}", line(&starter));
        let e = Scenarios::from_bytes("m", text.as_bytes(), Some(&m)).unwrap_err();
        assert!(
            e.starts_with("m:2: content: masked content: relic \"Nunchaku\""),
            "{e}"
        );
        let t = Scenarios::from_bytes("m", text.as_bytes(), None).unwrap();
        assert_eq!(t.content_refusal(Some(&m)), Some(e));
        assert_eq!(t.content_refusal(Some(&ContentMask::all())), None);
        assert_eq!(t.content_refusal(None), None);
    }

    #[test]
    fn used_ids_are_what_spec_refusal_reads() {
        // The fast content check (`Used::allowed_by`) must agree with `spec_refusal` for every
        // mask with one id off: an id of a family `spec_refusal` reads refuses the spec iff the
        // spec holds it, and `Used` records it iff it does; ids of the other families (monsters,
        // events) never refuse a spec.
        use sts_engine::content::Family;
        let s = sample(1);
        let mut used = Used::default();
        used.add(&s);
        let mut n = [0usize; 2];
        for f in Family::ALL {
            for i in 0..f.count() {
                let mut m = ContentMask::all();
                m.set(f, i, false);
                let refused = m.spec_refusal(&s).is_some();
                assert_eq!(refused, !used.allowed_by(&m), "{f:?} {i}");
                n[refused as usize] += 1;
            }
        }
        // Burning Blood, Pen Nib, Nunchaku, Bottled Flame; Strike, Defend, Bash, Searing Blow;
        // three potions; Jaw Worm.
        assert_eq!(n[1], 4 + 4 + 3 + 1);
    }

    #[test]
    fn scans_count_every_bad_line_by_kind() {
        // A scan checks every line (a load stops at the first bad one): counts per kind, the first
        // ten lines of each, the first message, in file order, the same on any thread count.
        let ok = line(&sample(1));
        let dup = ok.replacen("{", "{\"v\":2,", 1);
        let unsupported = line(&CombatSpec {
            encounter: EncounterId::MysteriousSphere,
            ..sample(1)
        });
        let mut text = String::new();
        let (mut want_dup, mut want_unsup, mut good) = (Vec::new(), Vec::new(), 0u64);
        let n = 3 * (1 << 20) / ok.len();
        for i in 0..n {
            let l = i as u64 + 1;
            if i % 97 == 5 {
                text += &dup;
                want_dup.push(l);
            } else if i % 89 == 7 {
                text += &unsupported;
                want_unsup.push(l);
            } else if i % 50 == 3 {
                text += "\n";
            } else {
                text += &ok;
                good += 1;
            }
        }
        for threads in [1, 7] {
            let s = ScenarioTable::scan(Path::new("s"), text.as_bytes(), None, threads, &|_| None)
                .unwrap();
            assert_eq!((s.lines, s.good), (n as u64, good), "{threads}");
            assert_eq!(s.refused.len(), 2);
            let (c, lines, first) = &s.refused["duplicate_key"];
            assert_eq!(
                (*c, lines),
                (want_dup.len() as u64, &want_dup[..10].to_vec())
            );
            assert!(first.starts_with("duplicate field `v`"), "{first}");
            let (c, lines, first) = &s.refused["spec_unsupported"];
            assert_eq!(
                (*c, lines),
                (want_unsup.len() as u64, &want_unsup[..10].to_vec())
            );
            assert!(first.starts_with("spec: unsupported"), "{first}");
        }
        let clean = ScenarioTable::scan(Path::new("c"), ok.as_bytes(), None, 1, &|_| None).unwrap();
        assert_eq!((clean.lines, clean.good, clean.refused.len()), (1, 1, 0));
        // The extra check sees the good lines' specs; its refusals count with the others.
        let extra = |s: &CombatSpec| {
            (s.encounter == EncounterId::JawWorm).then(|| Refusal {
                kind: "extra",
                message: "a Jaw Worm".into(),
            })
        };
        let x = ScenarioTable::scan(Path::new("x"), text.as_bytes(), None, 3, &extra).unwrap();
        assert_eq!(x.good, 0);
        assert_eq!(x.refused["extra"].0, good);
        assert_eq!(x.refused["duplicate_key"].0, want_dup.len() as u64);
        // A refusal's kind names its class.
        let kind = |t: &str| parse_line(t, None).unwrap_err().kind;
        assert_eq!(kind(&dup), "duplicate_key");
        assert_eq!(kind(&ok.replace("\"meta\"", "\"x\"")), "unknown_key");
        assert_eq!(kind("{"), "not_json");
        assert_eq!(
            kind(&ok.replace("\"hp\":80", "\"hp\":80,\"hp\":8")),
            "spec_json"
        );
    }

    #[test]
    fn spec_floors_are_the_specs() {
        assert_eq!(SPEC_BOSS_FLOOR, SPEC_FLOORS.1 + 1);
        let mut s = CombatSpec::ironclad_starter(1, EncounterId::Cultist);
        for room in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            s.room = room;
            let boss = room == SpecRoom::Boss;
            for (floor, ok) in [
                (SPEC_FLOORS.0 - 1, false),
                (SPEC_FLOORS.0, true),
                (SPEC_FLOORS.1, true),
                (SPEC_BOSS_FLOOR, boss),
                (SPEC_BOSS_FLOOR + 1, false),
            ] {
                s.floor = floor;
                assert_eq!(s.validate().is_ok(), ok, "{room:?} floor {floor}");
            }
        }
    }

    /// A boss row may name floor 16 (Act 1's boss floor): it loads with its floor, fills the
    /// spec it was written from and starts on floor 16. The same row in an elite room is refused.
    #[test]
    fn a_boss_row_on_floor_16_loads_and_starts() {
        let mut s = CombatSpec::ironclad_starter(8, EncounterId::Hexaghost);
        s.room = SpecRoom::Boss;
        s.floor = SPEC_BOSS_FLOOR;
        let t = Scenarios::from_bytes("t", line(&s).as_bytes(), None).unwrap();
        let got = t.spec(0);
        assert_eq!(
            got,
            CombatSpec {
                seed: 0,
                ..s.clone()
            }
        );
        let g = sts_engine::spec::start_combat(
            &CombatSpec { seed: 8, ..got },
            sts_engine::trace::TraceOpts::NONE,
        )
        .unwrap();
        assert_eq!(g.floor_num, SPEC_BOSS_FLOOR);
        s.room = SpecRoom::Elite;
        let e = Scenarios::from_bytes("t", line(&s).as_bytes(), None).unwrap_err();
        assert!(e.starts_with("t:1: ") && e.contains("floor 16"), "{e}");
    }

    /// Rows of Acts 2 and 3 (M5 track R): they load with their act and floors, fill the spec they
    /// were written from, and the table reports its latest act; an Act-2 floor in an Act-1 row is
    /// refused (the spec's own rule).
    #[test]
    fn later_act_rows_load_with_their_act() {
        let mut a2 = CombatSpec::ironclad_starter(8, EncounterId::BookOfStabbing);
        (a2.act, a2.floor, a2.room) = (2, 25, SpecRoom::Elite);
        let mut a3 = CombatSpec::ironclad_starter(9, EncounterId::Hexaghost);
        (a3.act, a3.floor, a3.room) = (3, 50, SpecRoom::Boss);
        let text = format!("{}{}{}", line(&sample(1)), line(&a2), line(&a3));
        let t = Scenarios::from_bytes("t", text.as_bytes(), None).unwrap();
        assert_eq!((t.len(), t.max_act()), (3, 3));
        assert_eq!(
            t.spec(1),
            CombatSpec {
                seed: 0,
                ..a2.clone()
            }
        );
        assert_eq!(t.spec(2), CombatSpec { seed: 0, ..a3 });
        let one = Scenarios::from_bytes("t", line(&sample(1)).as_bytes(), None).unwrap();
        assert_eq!(one.max_act(), 1);
        a2.act = 1;
        let e = Scenarios::from_bytes("t", line(&a2).as_bytes(), None).unwrap_err();
        assert!(e.starts_with("t:1: ") && e.contains("floor 25"), "{e}");
    }

    #[test]
    fn large_inputs_split_across_threads_in_order() {
        // More than one block and many parse pieces: the rows keep file order and line numbers,
        // and the table is the same for any thread count.
        let a = line(&sample(1));
        let b = line(&CombatSpec::ironclad_starter(2, EncounterId::Cultist));
        let mut text = String::new();
        let n = 2 * BLOCK / a.len() + 100;
        for i in 0..n {
            text += if i.is_multiple_of(3) { &b } else { &a };
            if i == n / 2 {
                text += "\n";
            }
        }
        let one = ScenarioTable::read(Path::new("x"), text.as_bytes(), None, 1).unwrap();
        let many = ScenarioTable::read(Path::new("x"), text.as_bytes(), None, 7).unwrap();
        assert_eq!(one.len(), n);
        assert_eq!(one.digest, many.digest);
        assert_eq!(one.rows, many.rows);
        assert_eq!(one.lines, many.lines);
        assert_eq!(many.line(n / 2), n as u64 / 2 + 1);
        assert_eq!(many.line(n / 2 + 1), n as u64 / 2 + 3);
        assert_eq!(many.spec(3).encounter, EncounterId::Cultist);
        assert_eq!(
            many.spec(n - 1),
            many.spec(if (n - 1).is_multiple_of(3) { 0 } else { 1 })
        );
        // A bad line deep in the file names its own line.
        let bad = format!("{text}{{}}\n");
        let e = ScenarioTable::read(Path::new("x"), bad.as_bytes(), None, 7)
            .err()
            .unwrap();
        assert!(e.starts_with(&format!("x:{}: ", n + 2)), "{e}");
    }
}
