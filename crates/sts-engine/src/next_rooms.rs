//! Java: (none) — the observation's four "next room" bags (docs/research/2026-10-11-map-paths-
//! spec.md §2.2): the public distribution of what the next MONSTER room, the next ELITE room
//! and the next `?` room would bring, as a function of the public state and history alone,
//! never of the lists' unseen tails, the streams or the seed. The determinizer
//! ([`crate::determinize`]) samples the same distributions world by world; this module writes
//! them out, so two games that differ only in hidden state write the same bags (the test
//! `tests/it/next_rooms.rs` checks that, and the bags against the determinizer's frequencies).
//!
//! **Bag 1, NEXT_MONSTER**, and **bag 2, NEXT_ELITE**: the encounter the next MONSTER (ELITE)
//! room's `getMonsterForRoomCreation` (`getEliteMonsterForRoomCreation`,
//! J:dungeons/AbstractDungeon.java:1978-1996) would hand out. The act's lists were generated at
//! its start by `populateMonsterList` and `populateFirstStrongEnemy` (:1104-1143) over the
//! act's pools (J:dungeons/Exordium.java:101-149, TheCity.java:84-127, TheBeyond.java:81-122):
//! a roll is a draw from the pool's normalised weights, redrawn while it repeats the list's
//! last entry (or, for `monsterList`, the one before it), or, for the first strong entry, while
//! `generateExclusions()` of the last weak entry holds it; so the entry at generation index
//! `idx` is the pool restricted by its rule and renormalised, given the entries before it. The
//! public history ([`ListRecord`]: the entries handed out, the last two of them) fixes the
//! index of the next entry to be handed out (the one after the current fight while its room
//! lasts; a `?` that rolls a fight pops the same list) and its predecessors, so the bag is that
//! restricted pool: weak pool with the no-repeat rules, the first strong one with the
//! exclusions alone (TheBeyond's 3 Darklings may sit two after itself), the strong ones with the
//! no-repeat rules; elites with no repeat of the last. A forced head (a scenario row's
//! encounter, public) is the bag until its room is entered. A probability is the raw weight over
//! the allowed raw weights, in f64: the roll's f32 running total moves each by about 1e-7,
//! under the bag's 1e-4 resolution.
//!
//! **Bag 3, QROLL**: `EventHelper.roll` (J:helpers/EventHelper.java:90-196) on the public
//! chances: the 100-slot table ([`event_helper::result_table`]) gives each outcome its slots
//! over 100 (the roll `(int)(nextFloat() * 100.0F)` is uniform over the slots up to the f32
//! product's rounding at the boundaries, about 6e-6 in all); Tiny Chest at counter 3 forces
//! TREASURE; Juzu Bracelet turns MONSTER into EVENT; a roll from a shop room has no SHOP slot.
//! ELITE needs the "DeadlyEvents" mod: never.
//!
//! **Bag 4, EVENT**: `generateEvent` (:1998-2014) given an EVENT outcome: with
//! `shrineChance` 0.25 a shrine (`getShrine`, :2016-2077: the shrine list plus the special
//! one-time events whose condition holds, uniform) while the shrine or special list is
//! non-empty, else an event; otherwise an event (`getEvent`, :2079-2127: the event list's
//! entries whose condition holds, uniform), falling back to a shrine when none holds. The
//! conditions ([`events::event_allowed`], [`events::special_event_allowed`]) read the state the
//! pick sees, which is the state after `nextRoomTransition` (:1792-1948) has entered the `?`:
//! the bag projects `floorNum + 1`, the next row's `currMapNode.y` (row 0 before the act's
//! first room), the gold the room entry's relics add before the roll (Maw Bank's 12 while not
//! used up, Ssserpent Head's 50 for a `?` node, J:relics/MawBank.java:22-27,
//! SsserpentHead.java:21-26; none under Ectoplasm) and the HP Bloody Idol heals on each of those
//! gains (`gainGold` → `onGainGold` → `heal(5, true)`, J:characters/AbstractPlayer.java:799-813,
//! relics/BloodyIdol.java:20-24: capped at max HP, nothing under Mark of the Bloom; Magic
//! Flower's ×1.5 needs the current room in combat, which the room being left is not; the
//! player's powers were cleared by `resetPlayer`), the rest (max HP, relics, the deck) as it
//! stands. Exact at a MAP decision whose `?` is an option (the HP conditions included);
//! elsewhere the approximation is that the `?` is the next room entered from this state (a
//! fight's rewards, a shop's purchases, a rest's heal and the current room's own list pops are
//! not applied). The branch Java cannot take (a shrine branch with no candidate throws; "no
//! events or shrines left" is a stop) gives its mass to the other branch, so a bag always sums
//! to one while any candidate exists; unreachable without a mask. The lists' order does not
//! matter: each pick is uniform over its filtered list (and the rows come out by id, below).
//!
//! **The act** is the dungeon's `actNum` (`g.act_num`): a game with a map is never a combat
//! scenario, whatever its `stop` (a bare run's default config is `combat_end`), so
//! `determinize::dungeon_act`'s Exordium stand-in does not apply; all four bags read it.
//!
//! **Empty bags** (undefined): a game without an act's map (a combat scenario: its dungeon is a
//! stand-in, never read); from the boss room's entry (`DungeonMap.atBoss`, set by `getBoss`)
//! until the next act's constructor (its lists do not exist yet; the old act's hidden
//! `monsterList` head would be popped unseen); bag 1 and bags 3-4 in TheEnding (no MONSTER room
//! and no `?` node: its boss room's exit pops `monsterList`, but no room hands an entry out); a
//! list Java would run out of (a 14th strong hallway fight: the refill's `generateExclusions`
//! throws on the empty list; TheEnding's fixed elite list past its three entries); an entry
//! whose predecessors were popped unseen. TheEnding's fixed elite list
//! (J:dungeons/TheEnding.java:161-171) gives bag 2 one entry at p 10000 while an entry is left.
//! An elite refill's first entry (`generateElites(10)` on the empty list, generation index a
//! multiple of 10) sees no predecessor, as in Java.
//!
//! **Rows:** `(bag, id, p)` grouped by bag in order 1..4, by `id` within a bag (never in a
//! list's order: sts-env's hidden-state tests permute the event lists), `p` in 1/10000 rounded
//! so each non-empty bag sums to exactly 10000 (the largest entry absorbs the residual, the
//! first by id among equals; an entry that rounds to 0 is left out). `id`: bags 1-2
//! `EncounterId::index() + 1` (the coding of `scalars.act_boss_id`), bag 3 the `room_symbol`
//! enum code (`E_ROOM_SYMBOL` in sts-env's `schema.rs`: MONSTER 1, ELITE 2, SHOP 4, TREASURE 5,
//! EVENT 6, the constants below), bag 4 `EventId::index() + 1` (the coding of
//! `scalars.event_id`). Allocation-free: the candidates accumulate on the stack.

use crate::Game;
use crate::characters::abstract_player::{get_relic, has_relic};
use crate::content::{self, ActMonsterLists, ContentMask};
use crate::determinize::{self, HallwaySlot};
use crate::events::{self, EventSight, SHRINE_CHANCE};
use crate::game::ListRecord;
use crate::generated::ids::{EncounterId, EventId, RelicId};
use crate::generated::lists::Weighted;
use crate::helpers::event_helper::{self, RoomResult};
use crate::rooms::RoomClass;

/// The table's rows (the spec's `bags [48, 3]`).
pub const BAG_ROWS: usize = 48;

pub const BAG_NEXT_MONSTER: u8 = 1;
pub const BAG_NEXT_ELITE: u8 = 2;
pub const BAG_QROLL: u8 = 3;
pub const BAG_EVENT: u8 = 4;

/// Bag 3's ids: the `room_symbol` enum codes of sts-env's `E_ROOM_SYMBOL` (`schema.rs`), which
/// the env asserts against these.
pub const SYMBOL_MONSTER: i16 = 1;
pub const SYMBOL_ELITE: i16 = 2;
pub const SYMBOL_SHOP: i16 = 4;
pub const SYMBOL_TREASURE: i16 = 5;
pub const SYMBOL_EVENT: i16 = 6;

/// A probability of one in a row's units.
pub const P_ONE: i32 = 10_000;

/// One row: `p` in 1/10000 of its bag.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BagRow {
    pub bag: u8,
    pub id: i16,
    pub p: i16,
}

/// The four bags' rows, grouped by bag in order; `len` rows written, `overflow` the rows that
/// did not fit (the env counts them in `scalars.obs_overflow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextRoomBags {
    pub rows: [BagRow; BAG_ROWS],
    pub len: usize,
    pub overflow: u32,
}

impl Default for NextRoomBags {
    fn default() -> Self {
        NextRoomBags {
            rows: [BagRow::default(); BAG_ROWS],
            len: 0,
            overflow: 0,
        }
    }
}

impl NextRoomBags {
    pub fn clear(&mut self) {
        self.rows = [BagRow::default(); BAG_ROWS];
        self.len = 0;
        self.overflow = 0;
    }

    /// The rows written.
    pub fn rows(&self) -> &[BagRow] {
        &self.rows[..self.len]
    }

    /// Bag `bag`'s rows (contiguous: the bags are written in order).
    pub fn bag(&self, bag: u8) -> &[BagRow] {
        let rows = self.rows();
        let start = rows.iter().position(|r| r.bag == bag).unwrap_or(rows.len());
        let end = rows[start..]
            .iter()
            .position(|r| r.bag != bag)
            .map_or(rows.len(), |n| start + n);
        &rows[start..end]
    }
}

/// The four bags of `g`'s public state (module docs) into `out`.
pub fn next_room_bags(g: &Game, out: &mut NextRoomBags) {
    out.clear();
    // A game without a map is a combat scenario (module docs); with one, the act is the
    // dungeon's own whatever the stop (not `determinize::dungeon_act`, which reads 1 under
    // `combat_end`).
    if g.map.height() == 0 || g.map.at_boss {
        return;
    }
    let act = g.act_num;
    if !(1..=4).contains(&act) {
        return;
    }
    let mut acc = Acc::new();
    next_hallway(g, act, &mut acc);
    acc.flush(BAG_NEXT_MONSTER, out);
    next_elite(g, act, &mut acc);
    acc.flush(BAG_NEXT_ELITE, out);
    if act != 4 {
        q_roll(g, &mut acc);
        acc.flush(BAG_QROLL, out);
        q_event(g, &mut acc);
        acc.flush(BAG_EVENT, out);
    }
}

// ---------------------------------------------------------------------------------------------
// The candidates' accumulator.

/// Every `EventId` (53) fits: the largest candidate set is bag 4's.
const ACC_CAP: usize = 64;

const _: () = assert!(EventId::ALL.len() <= ACC_CAP);

/// A bag's candidates and their unnormalised weights, on the stack.
struct Acc {
    ids: [i16; ACC_CAP],
    w: [f64; ACC_CAP],
    len: usize,
}

impl Acc {
    fn new() -> Acc {
        Acc {
            ids: [0; ACC_CAP],
            w: [0.0; ACC_CAP],
            len: 0,
        }
    }

    /// Adds `w` to `id`'s weight (a repeated id merges).
    fn push(&mut self, id: i16, w: f64) {
        if let Some(i) = self.ids[..self.len].iter().position(|&x| x == id) {
            self.w[i] += w;
            return;
        }
        debug_assert!(
            self.len < ACC_CAP,
            "a bag with more than {ACC_CAP} candidates"
        );
        if self.len < ACC_CAP {
            self.ids[self.len] = id;
            self.w[self.len] = w;
            self.len += 1;
        }
    }

    /// The candidates as bag `bag`'s rows, in id order: `round(w / total * 10000)` each, the
    /// largest weight's row (the first in id order among equals) absorbing the residual so the
    /// bag sums to exactly [`P_ONE`]; rows at 0 are left out; rows past [`BAG_ROWS`] count in
    /// `overflow`. Leaves the accumulator empty. The candidates arrive in their list's order,
    /// which the bags must not show (sts-env's hidden-state tests permute the event lists: two
    /// games that differ only in it push the same events in another order), so the rows, the
    /// total's summation order and the row that absorbs the residual all follow the ids instead.
    fn flush(&mut self, bag: u8, out: &mut NextRoomBags) {
        let n = self.len;
        self.len = 0;
        for i in 1..n {
            let mut j = i;
            while j > 0 && self.ids[j - 1] > self.ids[j] {
                self.ids.swap(j - 1, j);
                self.w.swap(j - 1, j);
                j -= 1;
            }
        }
        let total: f64 = self.w[..n].iter().sum();
        if n == 0 || total <= 0.0 {
            return;
        }
        let mut p = [0i32; ACC_CAP];
        let mut sum = 0;
        let mut largest = 0;
        for (i, (p, &w)) in p[..n].iter_mut().zip(&self.w[..n]).enumerate() {
            // Round half up (the weights are non-negative; not a Java rounding).
            *p = (w / total * P_ONE as f64 + 0.5) as i32;
            sum += *p;
            if w > self.w[largest] {
                largest = i;
            }
        }
        p[largest] += P_ONE - sum;
        debug_assert!(p[largest] > 0);
        for (&id, &p) in self.ids[..n].iter().zip(&p[..n]) {
            if p <= 0 {
                continue;
            }
            if out.len < BAG_ROWS {
                out.rows[out.len] = BagRow {
                    bag,
                    id,
                    p: p as i16,
                };
                out.len += 1;
            } else {
                out.overflow += 1;
            }
        }
    }
}

fn encounter_id(e: EncounterId) -> i16 {
    e.index() as i16 + 1
}

fn event_id(e: EventId) -> i16 {
    e.index() as i16 + 1
}

// ---------------------------------------------------------------------------------------------
// Bags 1-2.

/// The pool's entries the mask keeps and `allowed` admits, with their raw weights.
fn pool_into(
    acc: &mut Acc,
    raw: &[Weighted],
    mask: Option<&ContentMask>,
    allowed: impl Fn(EncounterId) -> bool,
) {
    for w in raw {
        if mask.is_none_or(|m| m.encounter(w.encounter)) && allowed(w.encounter) {
            acc.push(encounter_id(w.encounter), w.weight as f64);
        }
    }
}

/// TheEnding's fixed elite list (three "Shield and Spear"; `the_ending::generate_monsters`): the
/// entry after the current one, while one is left (`taken + unseen` pops and takes of three).
fn ending_list(rec: &ListRecord, acc: &mut Acc) {
    if rec.taken + rec.unseen < 3 {
        acc.push(encounter_id(EncounterId::ShieldAndSpear), 1.0);
    }
}

/// Bag 1 (module docs): `monsterList`'s next entry to be handed out.
fn next_hallway(g: &Game, act: i32, acc: &mut Acc) {
    // TheEnding has no MONSTER room: the next one's encounter is undefined.
    if act == 4 {
        return;
    }
    let rec = &g.det.monster;
    if let Some(f) = rec.forced
        && !rec.head_live
    {
        acc.push(encounter_id(f), 1.0);
        return;
    }
    // Entries popped unseen (a boss room's exit) hide the predecessors: undefined.
    if rec.unseen > 0 {
        return;
    }
    let lists = ActMonsterLists::get(act);
    // Past the act's list Java's refill throws (`generateExclusions` on the empty list).
    let Some(slot) = determinize::hallway_slot(lists.weak_count as u32, rec.taken) else {
        return;
    };
    let mask = g.content_mask.as_ref();
    let [prev2, prev1] = rec.recent;
    match slot {
        // `populateMonsterList`: not the last entry, nor the one before it once the list has
        // two (`recent[0]` is `None` until two were handed out).
        HallwaySlot::Weak => pool_into(acc, lists.weak, mask, |e| {
            Some(e) != prev1 && Some(e) != prev2
        }),
        // `populateFirstStrongEnemy`: outside the last weak entry's exclusions, no other rule.
        HallwaySlot::FirstStrong => {
            let Some(last) = prev1 else {
                return;
            };
            let exclusions = content::act_exclusions(act, last);
            pool_into(acc, lists.strong, mask, |e| !exclusions.contains(&e))
        }
        HallwaySlot::Strong => pool_into(acc, lists.strong, mask, |e| {
            Some(e) != prev1 && Some(e) != prev2
        }),
    }
}

/// Bag 2 (module docs): `eliteMonsterList`'s next entry to be handed out.
fn next_elite(g: &Game, act: i32, acc: &mut Acc) {
    let rec = &g.det.elite;
    if let Some(f) = rec.forced
        && !rec.head_live
    {
        acc.push(encounter_id(f), 1.0);
        return;
    }
    if act == 4 {
        ending_list(rec, acc);
        return;
    }
    if rec.unseen > 0 {
        return;
    }
    let lists = ActMonsterLists::get(act);
    // `populateMonsterList(…, elites = true)`: not the last entry; a refill's first entry
    // (`generateElites(10)` on the empty list) has none.
    let prev = if !rec.taken.is_multiple_of(10) {
        rec.recent[1]
    } else {
        None
    };
    pool_into(acc, lists.elites, g.content_mask.as_ref(), |e| {
        Some(e) != prev
    });
}

// ---------------------------------------------------------------------------------------------
// Bags 3-4.

/// Bag 3 (module docs): the `?` roll's outcome.
fn q_roll(g: &Game, acc: &mut Acc) {
    // Tiny Chest: `counter++` then `== 4` forces TREASURE (J:helpers/EventHelper.java:95-100).
    if let Some(i) = get_relic(g, RelicId::TinyChest)
        && g.player.relics[i].counter + 1 == 4
    {
        acc.push(SYMBOL_TREASURE, 1.0);
        return;
    }
    let table = event_helper::result_table(&g.event_chances, g.room.class == RoomClass::ShopRoom);
    let juzu = has_relic(g, RelicId::JuzuBracelet);
    let (mut monster, mut elite, mut shop, mut treasure, mut event) = (0, 0, 0, 0, 0);
    for r in table {
        match r {
            RoomResult::Monster if juzu => event += 1,
            RoomResult::Monster => monster += 1,
            RoomResult::Elite => elite += 1,
            RoomResult::Shop => shop += 1,
            RoomResult::Treasure => treasure += 1,
            RoomResult::Event => event += 1,
        }
    }
    for (id, slots) in [
        (SYMBOL_MONSTER, monster),
        (SYMBOL_ELITE, elite),
        (SYMBOL_SHOP, shop),
        (SYMBOL_TREASURE, treasure),
        (SYMBOL_EVENT, event),
    ] {
        if slots > 0 {
            acc.push(id, slots as f64);
        }
    }
}

/// The state `generateEvent`'s conditions would read in the `?` room entered next from `g`
/// (module docs): the floor after this one, the next row (row 0 before the first room), the
/// gold after the room entry's relics and the HP after Bloody Idol's heals on that gold. Public
/// for sts-env's cache of the bags, which keys on bag 4's conditions under this sight.
pub fn sight_on_entry(g: &Game) -> EventSight {
    let mut s = EventSight::now(g);
    s.floor_num += 1;
    s.node_y = if g.first_room_chosen {
        g.curr_map_node.1 + 1
    } else {
        0
    };
    // `onEnterRoom(nextRoom.room)` (J:dungeons/AbstractDungeon.java:1871-1875) before the roll
    // (:1884-1890): Maw Bank's `gainGold(12)` in every room while not used up, Ssserpent
    // Head's `gainGold(50)` for an EventRoom node; `gainGold` does nothing under Ectoplasm.
    if has_relic(g, RelicId::Ectoplasm) {
        return s;
    }
    let mut gains = 0;
    if let Some(i) = get_relic(g, RelicId::MawBank)
        && !g.player.relics[i].used_up
    {
        s.gold = s.gold.wrapping_add(12);
        gains += 1;
    }
    if has_relic(g, RelicId::SsserpentHead) {
        s.gold = s.gold.wrapping_add(50);
        gains += 1;
    }
    // Each gain's `onGainGold`: Bloody Idol's `heal(5, true)` (J:relics/BloodyIdol.java:20-24,
    // core/AbstractCreature.java:408-449): the relics' `onPlayerHeal` (Mark of the Bloom's 0;
    // Magic Flower's ×1.5 only with the current room in combat, and the room being left is
    // not), no powers (`resetPlayer` cleared them, dungeons/AbstractDungeon.java:1773),
    // `currentHealth` capped at max HP.
    if has_relic(g, RelicId::BloodyIdol) && !has_relic(g, RelicId::MarkOfTheBloom) {
        for _ in 0..gains {
            s.hp = s.hp.wrapping_add(5);
            if s.hp > g.player.c.max_hp {
                s.hp = g.player.c.max_hp;
            }
        }
    }
    s
}

/// Bag 4 (module docs): the event an EVENT outcome would start.
fn q_event(g: &Game, acc: &mut Acc) {
    let s = sight_on_entry(g);
    let shrines = g.shrine_list.len()
        + g.special_one_time_event_list
            .iter()
            .filter(|&&e| events::special_event_allowed(g, e, &s))
            .count();
    let events_n = g
        .event_list
        .iter()
        .filter(|&&e| events::event_allowed(g, e, &s))
        .count();
    // generateEvent (:1998-2014): `rng.random(1.0F) < shrineChance` → getShrine while either
    // list is non-empty (a branch with no candidate throws in Java: its mass goes to the
    // events), else getEvent; otherwise getEvent, which falls back to getShrine when no event's
    // condition holds. A branch without a recipient leaves its mass out: the flush renormalises.
    let shrine_lists_left = !g.shrine_list.is_empty() || !g.special_one_time_event_list.is_empty();
    let (mut shrine_mass, mut event_mass) = (0.0f64, 0.0f64);
    if shrine_lists_left && shrines > 0 {
        shrine_mass += SHRINE_CHANCE as f64;
    } else {
        event_mass += SHRINE_CHANCE as f64;
    }
    if events_n > 0 {
        event_mass += 1.0 - SHRINE_CHANCE as f64;
    } else {
        shrine_mass += 1.0 - SHRINE_CHANCE as f64;
    }
    if shrines > 0 {
        let each = shrine_mass / shrines as f64;
        for &e in &g.shrine_list {
            acc.push(event_id(e), each);
        }
        for &e in &g.special_one_time_event_list {
            if events::special_event_allowed(g, e, &s) {
                acc.push(event_id(e), each);
            }
        }
    }
    if events_n > 0 {
        let each = event_mass / events_n as f64;
        for &e in &g.event_list {
            if events::event_allowed(g, e, &s) {
                acc.push(event_id(e), each);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The encounters' expected line-ups (spec §2.2b: the static table `encounter_meta`).

/// The pairs per encounter in [`encounter_monster_counts`] (Exordium Thugs has eight).
pub const ENCOUNTER_MONSTER_SLOTS: usize = 8;

/// The monsters `MonsterHelper.getEncounter(key)` (J:helpers/MonsterHelper.java:317-500)
/// builds for `id`, as `(monster_id, count)` pairs: `monster_id` is `MonsterId::index() + 1`
/// (the coding of `monsters.monster_id`), `count` the **expected** number of that monster in the
/// constructed group in units of 1/100 (a fixed line-up is exact; a random one the expectation
/// under its spawn rule, rounded to the nearest unit: thirds read 33, 67, 133, sixths 17), the
/// unused pairs `(0, 0)`. Only what the constructor builds counts: the monsters a fight spawns
/// later (Slime Boss's splits, the Automaton's orbs, the Collector's torch heads, Reptomancer's
/// further daggers, Rally's gremlins) are not in the line-up. The rules (`monster_helper`):
/// Gremlin Gang draws four without replacement from `[Warrior ×2, Thief ×2, Fat ×2, Tsundere,
/// Wizard]` (:666-694: a key with k copies is expected 4k/8 times); Gremlin Leader's two
/// `spawnGremlin`s draw with replacement from the same pool (:696-707); `spawnShapes` draws
/// three (3 Shapes) or four (4 Shapes) without replacement from `[Repulsor ×2, Exploder ×2,
/// Spiker ×2]` (:560-595); `getAncientShape` is uniform over the three (:535-544); Lots of
/// Slimes builds all five of `[SpikeSlime_S ×3, AcidSlime_S ×2]` (:610-664); Small Slimes is a
/// coin between `{SpikeSlime_S, AcidSlime_M}` and `{AcidSlime_S, SpikeSlime_M}` (:597-608); Large
/// Slime a coin between AcidSlime_L and SpikeSlime_L (:331-336); each louse of 2 and 3 Louse a
/// coin between the normal and the defensive one (:758-760); Exordium Thugs is one weak
/// wildlife pick (a louse, SpikeSlime_M or AcidSlime_M, uniform; the louse's coin) and one
/// strong humanoid (Cultist, a slaver (coin red/blue) or Looter, uniform) (:709-714, 731-737,
/// 746-752); Exordium Wildlife one strong wildlife pick (Fungi Beast or Jaw Worm) and one weak
/// one (:716-752). The keys without a port (4 Byrds, the two "Flame Bruiser" keys, Mysterious
/// Sphere, Snecko and Mystics) follow the Java (:379-386, 440-450, 461-462, 483-486).
/// Deterministic and allocation-free; the Monte Carlo through the engine's own constructor is
/// `tests/it/next_rooms.rs`.
pub fn encounter_monster_counts(id: EncounterId) -> [(i16, i16); ENCOUNTER_MONSTER_SLOTS] {
    use crate::generated::ids::MonsterId as M;
    use EncounterId as E;
    let pairs: &[(M, i16)] = match id {
        E::FungiBeasts2 => &[(M::FungiBeast, 200)],
        E::Louse2 => &[(M::FuzzyLouseNormal, 100), (M::FuzzyLouseDefensive, 100)],
        E::OrbWalkers2 => &[(M::OrbWalker, 200)],
        E::Thieves2 => &[(M::Looter, 100), (M::Mugger, 100)],
        E::Byrds3 => &[(M::Byrd, 300)],
        E::Cultists3 => &[(M::Cultist, 300)],
        E::Darklings3 => &[(M::Darkling, 300)],
        E::Louse3 => &[(M::FuzzyLouseNormal, 150), (M::FuzzyLouseDefensive, 150)],
        E::Sentries3 => &[(M::Sentry, 300)],
        E::Shapes3 => &[(M::Repulsor, 100), (M::Exploder, 100), (M::Spiker, 100)],
        E::Byrds4 => &[(M::Byrd, 400)],
        E::Shapes4 => &[(M::Repulsor, 133), (M::Exploder, 133), (M::Spiker, 133)],
        E::Automaton => &[(M::BronzeAutomaton, 100)],
        E::AwakenedOne => &[(M::Cultist, 200), (M::AwakenedOne, 100)],
        E::BlueSlaver => &[(M::SlaverBlue, 100)],
        E::BookOfStabbing => &[(M::BookOfStabbing, 100)],
        E::CenturionAndHealer => &[(M::Centurion, 100), (M::Healer, 100)],
        E::Champ => &[(M::Champ, 100)],
        E::Chosen => &[(M::Chosen, 100)],
        E::ChosenAndByrds => &[(M::Byrd, 100), (M::Chosen, 100)],
        E::Collector => &[(M::TheCollector, 100)],
        E::ColosseumNobs => &[(M::SlaverBoss, 100), (M::GremlinNob, 100)],
        E::ColosseumSlavers => &[(M::SlaverBlue, 100), (M::SlaverRed, 100)],
        E::Cultist => &[(M::Cultist, 100)],
        E::CultistAndChosen => &[(M::Cultist, 100), (M::Chosen, 100)],
        E::DonuAndDeca => &[(M::Deca, 100), (M::Donu, 100)],
        E::ExordiumThugs => &[
            (M::FuzzyLouseNormal, 17),
            (M::FuzzyLouseDefensive, 17),
            (M::SpikeSlimeM, 33),
            (M::AcidSlimeM, 33),
            (M::Cultist, 33),
            (M::SlaverRed, 17),
            (M::SlaverBlue, 17),
            (M::Looter, 33),
        ],
        E::ExordiumWildlife => &[
            (M::FungiBeast, 50),
            (M::JawWorm, 50),
            (M::FuzzyLouseNormal, 17),
            (M::FuzzyLouseDefensive, 17),
            (M::SpikeSlimeM, 33),
            (M::AcidSlimeM, 33),
        ],
        E::FlameBruiser1Orb => &[(M::Reptomancer, 100), (M::Dagger, 100)],
        E::FlameBruiser2Orb => &[(M::Dagger, 200), (M::Reptomancer, 100)],
        E::GiantHead => &[(M::GiantHead, 100)],
        E::GremlinGang => &[
            (M::GremlinWarrior, 100),
            (M::GremlinThief, 100),
            (M::GremlinFat, 100),
            (M::GremlinTsundere, 50),
            (M::GremlinWizard, 50),
        ],
        E::GremlinLeader => &[
            (M::GremlinWarrior, 50),
            (M::GremlinThief, 50),
            (M::GremlinFat, 50),
            (M::GremlinTsundere, 25),
            (M::GremlinWizard, 25),
            (M::GremlinLeader, 100),
        ],
        E::GremlinNob => &[(M::GremlinNob, 100)],
        E::Hexaghost => &[(M::Hexaghost, 100)],
        E::JawWorm => &[(M::JawWorm, 100)],
        E::JawWormHorde => &[(M::JawWorm, 300)],
        E::Lagavulin | E::LagavulinEvent => &[(M::Lagavulin, 100)],
        E::LargeSlime => &[(M::AcidSlimeL, 50), (M::SpikeSlimeL, 50)],
        E::Looter => &[(M::Looter, 100)],
        E::LotsOfSlimes => &[(M::SpikeSlimeS, 300), (M::AcidSlimeS, 200)],
        E::MaskedBandits => &[
            (M::BanditChild, 100),
            (M::BanditLeader, 100),
            (M::BanditBear, 100),
        ],
        E::Maw => &[(M::Maw, 100)],
        E::MysteriousSphere => &[
            (M::Spiker, 67),
            (M::Repulsor, 67),
            (M::Exploder, 67),
            (M::OrbWalker, 100),
        ],
        E::Nemesis => &[(M::Nemesis, 100)],
        E::OrbWalker => &[(M::OrbWalker, 100)],
        E::RedSlaver => &[(M::SlaverRed, 100)],
        E::Reptomancer => &[(M::Dagger, 200), (M::Reptomancer, 100)],
        E::SentryAndSphere => &[(M::Sentry, 100), (M::SphericGuardian, 100)],
        E::ShellParasite => &[(M::ShelledParasite, 100)],
        E::ShelledParasiteAndFungi => &[(M::ShelledParasite, 100), (M::FungiBeast, 100)],
        E::ShieldAndSpear => &[(M::SpireShield, 100), (M::SpireSpear, 100)],
        E::Slavers => &[
            (M::SlaverBlue, 100),
            (M::SlaverBoss, 100),
            (M::SlaverRed, 100),
        ],
        E::SlimeBoss => &[(M::SlimeBoss, 100)],
        E::SmallSlimes => &[
            (M::SpikeSlimeS, 50),
            (M::AcidSlimeM, 50),
            (M::AcidSlimeS, 50),
            (M::SpikeSlimeM, 50),
        ],
        E::SnakePlant => &[(M::SnakePlant, 100)],
        E::Snecko => &[(M::Snecko, 100)],
        E::SneckoAndMystics => &[(M::Healer, 200), (M::Snecko, 100)],
        E::SphereAnd2Shapes => &[
            (M::Spiker, 67),
            (M::Repulsor, 67),
            (M::Exploder, 67),
            (M::SphericGuardian, 100),
        ],
        E::SphericGuardian => &[(M::SphericGuardian, 100)],
        E::SpireGrowth => &[(M::Serpent, 100)],
        E::TheGuardian => &[(M::TheGuardian, 100)],
        E::TheHeart => &[(M::CorruptHeart, 100)],
        E::TheMushroomLair => &[(M::FungiBeast, 300)],
        E::TimeEater => &[(M::TimeEater, 100)],
        E::Transient => &[(M::Transient, 100)],
        E::WrithingMass => &[(M::WrithingMass, 100)],
    };
    debug_assert!(
        pairs.len() <= ENCOUNTER_MONSTER_SLOTS,
        "{id:?} lists {} monsters",
        pairs.len()
    );
    let mut out = [(0i16, 0i16); ENCOUNTER_MONSTER_SLOTS];
    for (slot, &(m, n)) in out.iter_mut().zip(pairs) {
        *slot = (m.index() as i16 + 1, n);
    }
    out
}
