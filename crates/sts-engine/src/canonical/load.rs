//! Java: (none) — the reader of the canonical state (docs/contracts/canonical_state.md): a
//! [`Game`] built from a state [`dump`](crate::canonical::dump) wrote, so that an engine can
//! adopt the state of another (the real game's, written by the bridge mod in the same format,
//! when the bridge has lost track of it: docs/research/2026-12-05-bridge-recovery-handoff.md).
//!
//! **The state is not a whole game.** It holds what lockstep compares, which leaves out what is
//! a function of the run's start (the map, the act's chances, the card and potion pools), a few
//! values both engines keep without comparing them (the last encounter's key, a screen's
//! leftovers outside its screen) and everything the engine keeps for the RL env alone (the
//! public-knowledge trackers, the determinizer's records). So [`load`] takes a game of the same
//! run for the start's parameters, builds a fresh run of them up to the state's act, and writes
//! the state over it; the uncompared values come in beside the state ([`extras`]); the env's
//! trackers start afresh.
//!
//! **Scope:** a state between rooms (the map up, its room complete), at a turn's plain decision
//! in a fight (no screen up, no action queued, no effect pending), at a card offer in it
//! ([`load_offer`]) or at Gambling Chip's hand selection ([`load_chip`]; the two a
//! fight's start can open on: the action suspended behind the screen and the queue behind it,
//! where the reader knows every action of it), or at a room's own decision
//! outside a fight ([`in_scope`] lists them: the merchant's room and the shop screen, the
//! reward screens, a rest site, a chest, a done room's Proceed, the card grids; of an event's
//! room the reward screen of an event that is over, and the dialog of a class whose dialog the
//! engine rebuilds, at every page and under the screens over it). Outside a
//! fight a decision reads state the canonical state holds only while its screen is the current
//! one, or not at all (the Proceed and cancel buttons, the stock behind a closed shop screen):
//! those come as side values too. **An event's dialog** is in the state as its buttons'
//! disabled flags alone: the labels and numbers the env shows are rebuilt by the event's class
//! from its fields and the game (`events::EventClass::relabel`; notes/design.md "The reader
//! takes an event's dialog"), and must give the state's buttons back. Anything else is refused
//! as [`LoadError::unsupported`], never guessed ([`in_scope`], and the refusals of each block).

use crate::actions::game_action_manager::{ActionManager, AmPhase};
use crate::actions::unique::gambling_chip_action::GamblingChipAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType};
use crate::canonical::dump::FORMAT;
use crate::canonical::fields::{CanonField, DeckCard};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::damage_arrays::DamageArrays;
use crate::dungeons::abstract_dungeon::{CardPool, card_pool};
use crate::events::{self, DialogOption, EventData, EventState, WaitTimer};
use crate::game::{FinalAct, Game};
use crate::generated::enums::{
    CardTarget, CardType, CurrentScreen, DamageType, EnemyType, Intent, PowerType, RelicTier,
    RoomPhase,
};
use crate::generated::ids::{
    CardId, EncounterId, EventId, MonsterId, OrbId, PotionId, PowerId, RelicId, StanceId,
};
use crate::monsters::{self, EnemyMoveInfo, MonRef};
use crate::orbs::{Orb, OrbSlots};
use crate::potions;
use crate::powers::{self, Power, PowerRef};
use crate::relics::{self, Relic};
use crate::rewards::chests::{Chest, ChestKind, RelicReward};
use crate::rewards::reward_item::{HiddenDraw, RelicDraw, RewardItem, RewardType};
use crate::rng::{Stream, StsRandom};
use crate::rooms::campfire_ui::CampfireUi;
use crate::rooms::shop_room::Shop;
use crate::rooms::{Room, RoomClass};
use crate::settle::DecisionKind;
use crate::shop::shop_screen::{ShopCard, ShopScreen};
use crate::shop::store_potion::StorePotion;
use crate::shop::store_relic::StoreRelic;
use crate::trace::TraceOpts;
use crate::ui::Ui;
use crate::ui::campfire::{CampfireOption, CampfireOptionKind};
use crate::vfx::{Effect, EffectLists};

/// Why a state was not loaded: where in it (`path`, a dotted JSON path) and what. `unsupported`
/// marks a well-formed state this reader does not cover yet (a fight in progress, an action in
/// the queue), as opposed to a state that is not canonical.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub unsupported: bool,
    pub path: String,
    pub what: String,
}

impl LoadError {
    /// A state that does not follow the contract.
    pub fn bad(what: impl Into<String>) -> LoadError {
        LoadError {
            unsupported: false,
            path: String::new(),
            what: what.into(),
        }
    }

    /// A state the reader does not cover.
    pub fn unsupported(what: impl Into<String>) -> LoadError {
        LoadError {
            unsupported: true,
            path: String::new(),
            what: what.into(),
        }
    }

    /// The error one level up: `key` in front of the path.
    pub fn at(mut self, key: &str) -> LoadError {
        self.path = if self.path.is_empty() {
            key.to_string()
        } else if self.path.starts_with('[') {
            format!("{key}{}", self.path)
        } else {
            format!("{key}.{}", self.path)
        };
        self
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.unsupported {
            "unsupported"
        } else {
            "malformed"
        };
        write!(f, "{kind} state at {:?}: {}", self.path, self.what)
    }
}

impl std::error::Error for LoadError {}

type Res<T> = Result<T, LoadError>;

/// `v[k]`: a key every state of the format has.
pub fn key<'a>(v: &'a Value, k: &str) -> Res<&'a Value> {
    v.get(k).ok_or_else(|| LoadError::bad("missing key").at(k))
}

pub fn as_bool(v: &Value) -> Res<bool> {
    v.as_bool()
        .ok_or_else(|| LoadError::bad(format!("not a bool: {v:?}")))
}

pub fn as_i32(v: &Value) -> Res<i32> {
    v.as_i64()
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| LoadError::bad(format!("not an int: {v:?}")))
}

pub fn as_str(v: &Value) -> Res<&str> {
    v.as_str()
        .ok_or_else(|| LoadError::bad(format!("not a string: {v:?}")))
}

pub fn as_arr(v: &Value) -> Res<&[Value]> {
    v.as_array()
        .ok_or_else(|| LoadError::bad(format!("not an array: {v:?}")))
}

/// A Java `float`: the 10-character string `"0x%08x"` of its bits (canonical_state.md §2).
pub fn as_f32(v: &Value) -> Res<f32> {
    let s = as_str(v)?;
    s.strip_prefix("0x")
        .filter(|h| h.len() == 8)
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .map(f32::from_bits)
        .ok_or_else(|| LoadError::bad(format!("not float bits: {s:?}")))
}

fn boolean(v: &Value, k: &str) -> Res<bool> {
    as_bool(key(v, k)?).map_err(|e| e.at(k))
}

fn int(v: &Value, k: &str) -> Res<i32> {
    as_i32(key(v, k)?).map_err(|e| e.at(k))
}

fn string<'a>(v: &'a Value, k: &str) -> Res<&'a str> {
    as_str(key(v, k)?).map_err(|e| e.at(k))
}

fn array<'a>(v: &'a Value, k: &str) -> Res<&'a [Value]> {
    as_arr(key(v, k)?).map_err(|e| e.at(k))
}

fn float(v: &Value, k: &str) -> Res<f32> {
    as_f32(key(v, k)?).map_err(|e| e.at(k))
}

/// A Java enum constant by name, with the generated `from_java_name`.
fn constant<T>(s: &str, of: fn(&str) -> Option<T>, what: &str) -> Res<T> {
    of(s).ok_or_else(|| LoadError::bad(format!("no {what} {s:?}")))
}

pub fn relic_id(v: &Value) -> Res<RelicId> {
    constant(as_str(v)?, RelicId::from_java_id, "relic id")
}

pub fn potion_id(v: &Value) -> Res<PotionId> {
    constant(as_str(v)?, PotionId::from_java_id, "potion id")
}

/// One declared field of an `f` object ([`crate::java_fields!`]'s `load`).
pub fn field<T: CanonField>(f: &Value, name: &str, cx: &LoadCx<'_>) -> Res<T> {
    T::load(key(f, name)?, cx).map_err(|e| e.at(name))
}

/// An id string as the id's own static name (a card's, a relic's, a potion's: what the classes
/// that declare a `string_list` hold); any other string is leaked, once per load of such a state.
pub fn intern(s: &str) -> &'static str {
    if let Some(c) = CardId::from_java_id(s) {
        return c.java_id();
    }
    if let Some(r) = RelicId::from_java_id(s) {
        return r.java_id();
    }
    if let Some(p) = PotionId::from_java_id(s) {
        return p.java_id();
    }
    Box::leak(s.to_string().into_boxed_str())
}

/// An orb record (canonical_state.md §9.4).
pub fn orb(v: &Value) -> Res<Orb> {
    let mut o = Orb::EMPTY;
    o.id = constant(string(v, "id")?, OrbId::from_java_id, "orb id")?;
    o.evoke_amount = int(v, "evoke_amount")?;
    o.passive_amount = int(v, "passive_amount")?;
    o.base_evoke_amount = int(v, "base_evoke_amount")?;
    o.base_passive_amount = int(v, "base_passive_amount")?;
    Ok(o)
}

/// A list of orb records.
pub fn orbs(v: &Value) -> Res<OrbSlots> {
    let mut out = OrbSlots::new();
    for o in as_arr(v)? {
        if out.len() >= crate::orbs::MAX_ORBS {
            return Err(LoadError::bad("more orb slots than the engine holds"));
        }
        out.push(orb(o)?);
    }
    Ok(out)
}

/// A stance record (canonical_state.md §9.5): its class.
pub fn stance(v: &Value) -> Res<StanceId> {
    constant(string(v, "id")?, StanceId::from_java_id, "stance id")
}

/// Where the card object of an ordinal lives in the loaded game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardSlot {
    /// A master-deck card: its index there and its `uid`.
    Master { index: usize, uid: u32 },
    /// A card object of the arena.
    Arena(CardRef),
}

/// The arena copies of master-deck cards a load hands out ([`LoadCx::card`]).
///
/// In Java one card object can be in the master deck and held elsewhere (the reward item whose
/// card was taken, the curse an event made and then gave). The engine keeps a master-deck card
/// as a value and such a holder's card in the arena, two objects with one `uid`, which the dump
/// writes as one record. Reading it back, the holder's reference names a master-deck ordinal:
/// it gets the next arena handle, and the copy is pushed when the load ends
/// ([`Twins::push`]), in the order the handles were given.
#[derive(Debug)]
pub struct Twins {
    /// The handle the next copy gets: the arena's next one once the card table is loaded.
    next: u32,
    /// `(master-deck index, the copy's handle)`, in handle order.
    made: Vec<(usize, CardRef)>,
}

impl Twins {
    fn of(&mut self, index: usize) -> CardRef {
        if let Some(&(_, c)) = self.made.iter().find(|&&(i, _)| i == index) {
            return c;
        }
        let c = CardRef(self.next);
        self.next += 1;
        self.made.push((index, c));
        c
    }

    /// Pushes the copies: each the master-deck card's value (its `uid` and `uuid` with it) with
    /// a damage array of its own.
    fn push(self, g: &mut Game) {
        for (index, want) in self.made {
            let mut c = g.player.master_deck[index].clone();
            c.multi_damage = g.damage_arrays.copy_opt(c.multi_damage);
            let got = g.cards.push(c);
            assert_eq!(got, want, "a card joined the arena during the load");
        }
    }
}

/// What a reference in the state resolves against: the objects loaded so far.
pub struct LoadCx<'a> {
    /// By ordinal (canonical_state.md §5.1).
    pub cards: &'a [CardSlot],
    /// By list position: `m<k>`.
    pub mons: &'a [MonRef],
    /// The player's relics, once loaded (an event's relic field names one of them).
    pub relics: &'a [Relic],
    /// The arena copies of master-deck cards handed out so far.
    pub twins: &'a std::cell::RefCell<Twins>,
}

impl LoadCx<'_> {
    fn slot(&self, v: &Value) -> Res<CardSlot> {
        let o = as_i32(v)?;
        usize::try_from(o)
            .ok()
            .and_then(|o| self.cards.get(o).copied())
            .ok_or_else(|| LoadError::bad(format!("card ordinal {o} outside the card table")))
    }

    /// A card object held outside the master deck (a pile's, a holder's): its arena handle. A
    /// holder of a card that is also in the master deck gets that card's arena copy ([`Twins`]).
    pub fn card(&self, v: &Value) -> Res<CardRef> {
        match self.slot(v)? {
            CardSlot::Arena(c) => Ok(c),
            CardSlot::Master { index, .. } => Ok(self.twins.borrow_mut().of(index)),
        }
    }

    pub fn card_opt(&self, v: &Value) -> Res<Option<CardRef>> {
        if v.is_null() {
            return Ok(None);
        }
        self.card(v).map(Some)
    }

    pub fn cards(&self, v: &Value) -> Res<Vec<CardRef>> {
        as_arr(v)?.iter().map(|c| self.card(c)).collect()
    }

    /// A master-deck card held by reference: its `uid`.
    pub fn master_uid_opt(&self, v: &Value) -> Res<Option<u32>> {
        if v.is_null() {
            return Ok(None);
        }
        match self.slot(v)? {
            CardSlot::Master { uid, .. } => Ok(Some(uid)),
            CardSlot::Arena(_) => Err(LoadError::bad(
                "a card outside the master deck where a master-deck card is held",
            )),
        }
    }

    /// A card a relic or an event holds by reference: in the master deck, or kept after it left.
    pub fn deck_card(&self, v: &Value) -> Res<DeckCard> {
        if v.is_null() {
            return Ok(DeckCard::None);
        }
        Ok(match self.slot(v)? {
            CardSlot::Master { uid, .. } => DeckCard::Master(uid),
            CardSlot::Arena(c) => DeckCard::Held(c),
        })
    }

    /// `"m<k>"` or null: a monster of the room's list.
    pub fn monster(&self, v: &Value) -> Res<Option<MonRef>> {
        match self.creature(v)? {
            None => Ok(None),
            Some(Creature::Monster(m)) => Ok(Some(m)),
            Some(Creature::Player) => Err(LoadError::bad("the player where a monster is held")),
        }
    }

    /// `"p"`, `"m<k>"` or null (protocol.md §8). A pending spawn (`"s<k>"`) is held only by a
    /// queued action, which this reader does not cover.
    pub fn creature(&self, v: &Value) -> Res<Option<Creature>> {
        if v.is_null() {
            return Ok(None);
        }
        let s = as_str(v)?;
        if s == "p" {
            return Ok(Some(Creature::Player));
        }
        if let Some(k) = s.strip_prefix('m').and_then(|k| k.parse::<usize>().ok()) {
            return self
                .mons
                .get(k)
                .map(|&m| Some(Creature::Monster(m)))
                .ok_or_else(|| LoadError::bad(format!("creature {s:?} outside the monster list")));
        }
        if s.starts_with('s') {
            return Err(LoadError::unsupported(format!("a pending spawn {s:?}")));
        }
        Err(LoadError::bad(format!("no creature reference {s:?}")))
    }

    /// A relic record (canonical_state.md §9.3) as a relic object.
    pub fn relic(&self, v: &Value) -> Res<Relic> {
        let id = relic_id(key(v, "id")?).map_err(|e| e.at("id"))?;
        let mut r = Relic::make_copy(id);
        r.counter = int(v, "counter")?;
        r.grayscale = boolean(v, "grayscale")?;
        r.used_up = boolean(v, "used_up")?;
        r.is_done = match string(v, "equip")? {
            "done" => true,
            "pending" => false,
            other => return Err(LoadError::bad(format!("equip {other:?}")).at("equip")),
        };
        r.pulse = v.get("pulse").is_some_and(|p| p.as_bool() == Some(true));
        let f = key(v, "f")?;
        if !f.is_null() {
            r.data = relics::load_f(id, f, self).map_err(|e| e.at("f"))?;
        }
        Ok(r)
    }
}

/// The relics whose logic reads the base class's `pulse` (J:relics/EmotionChip.java:22, 33,
/// SlaversCollar.java:50): the only ones whose `pulse` the engine keeps (`Relic::pulse`) and
/// the side value `relic_pulse` tells of. Everywhere else the field is the relic's glow.
pub fn reads_pulse(id: RelicId) -> bool {
    matches!(id, RelicId::EmotionChip | RelicId::SlaversCollar)
}

/// What a reader needs beside the canonical state (module docs): values both engines hold and
/// lockstep does not compare. The bridge mod writes them from the game's own fields; here they
/// are read off an engine game, for the round-trip tests.
///
/// - `last_combat_metric_key`: `AbstractDungeon.lastCombatMetricKey`, the last encounter built
///   (it masks `draw_x` of the five unseeded encounters in the dump; SpireShield's and
///   SpireSpear's fight reads it; the env observes it).
/// - `colorless_pool`: `colorlessCardPool.group`'s card ids in its order: the built order,
///   or the last shuffle's once `returnColorlessCard` shuffled it in this act (the next such
///   call shuffles from there). Always a list, here and from the mod; the reader takes the
///   built order as "not shuffled" (the engine's flag, which the world signature reads) and
///   null as the same.
/// - `map_rooms`: the act's map as rows of each node's room class (null for a node without a
///   room). The map is the seed's, except that a `?` node entered holds the room its roll made
///   (`nextRoomTransition` replaces the node's room; the map shows it from then on), which the
///   state tells of the current room alone. The reader checks the rest against its own map.
/// - `relic_statics`: the relic classes' mutable statics (`OrangePellets.SKILL`, `POWER`,
///   `ATTACK`, `CentennialPuzzle.usedThisCombat`), live inside a fight.
/// - `relic_pulse`: the indices in `player.relics` of the relics whose `pulse` is set, among
///   the relics whose logic reads it ([`reads_pulse`]: Slaver's Collar reads its own at the
///   fight's end; the state writes Emotion Chip's alone). Every other relic's `pulse` is its
///   glow (Pocketwatch pulses from the turn's start to the fourth card, Art of War until an
///   attack: J:relics/Pocketwatch.java, ArtOfWar.java:43), which the engine does not keep: the
///   mod leaves those out, and the reader ignores one named all the same.
/// - `screens`: the logic fields of the static screen objects outside their screen, where the
///   state has no block for them (canonical_state.md §6 "The screen blocks": the values are the
///   last use's, and the next `open` does not reset all of them): `grid`, `hand_select`,
///   `card_reward`, `combat_reward` and `boss_relic`, each with its block's scalar keys. And
///   the lists a room's decision reads while their screen is not the current one:
///   - `screens.shop`: in a shop room, `AbstractDungeon.shopScreen`'s record with the keys of
///     the state's `ui.shop` (the merchant's stock and prices, `purge_available`,
///     `actual_purge_cost`), whatever the current screen. Read while the screen is not SHOP;
///   - `screens.combat_reward.rewards`: `combatRewardScreen.rewards` as the state's reward item
///     records (`ui.combat_reward.rewards`: `relic_link` an index of this list), whatever the
///     current screen. Read while the screen is not COMBAT_REWARD (a shop's Orrery or Cauldron
///     left with items: the purge grid closes back to them,
///     J:dungeons/AbstractDungeon.java:2512-2516);
///   - `screens.combat_reward.room_slots`: one entry per item of `combatRewardScreen.rewards`,
///     the index in the room's `rewards` of the same `RewardItem` object
///     (`setupItemReward` copies the room's list, J:screens/CombatRewardScreen.java:69: the
///     objects are shared, and a claim marks the room's), or null for an item the screen alone
///     holds (the card rewards `setupItemReward` adds, Calling Bell's three relics) and for one
///     whose room is gone (`room.rewards.indexOf(item)` is -1: the list outlives its room
///     across an act's end; such an item's `relic_link` is written null). Read with either
///     list (the state's while the screen is COMBAT_REWARD, the side value's otherwise); the
///     reader checks each item against the room's item its slot names;
///   - `screens.cards`: the card records (§5.3) of the cards those two lists name that the
///     state's card table does not hold. In the two lists a card is named by its ordinal in the
///     state's card table (an int: the same object) or as `"x<k>"`: `screens.cards[k]` (here in
///     the order the lists first name them, the shop's colored then colorless cards, then the
///     reward items' cards; the reader takes any). Such a record's `uuid` is the state's class
///     number when a card of
///     the state's table holds the same UUID, else `-(1 + j)`, `j` numbering the UUID classes
///     met only among these cards, in their order;
///   - `screens.card_reward.r_item`: while the screen is CARD_REWARD, the index in
///     `combatRewardScreen.rewards` of `cardRewardScreen.rItem` (the item the screen was opened
///     from, J:screens/CardRewardScreen.java:51: the state says only whether it is set), null
///     when it is null or the list does not hold it; null on any other screen;
///   - `screens.grid.selected_count`: `gridSelectScreen.selectedCards.size()`. A closed grid
///     whose selection no consumer has taken yet (a shop's purge picked while the shop's reward
///     screen still holds items: docs/DEVIATIONS.md §7) is not in the state: refused;
///   - `screens.grid.hovered`: while the grid's confirm step is up (`confirmScreenUp`), the
///     ordinal in the state's card table of `gridSelectScreen.hoveredCard` (private,
///     J:screens/select/GridCardSelectScreen.java:42: the card the pick chose, which Confirm
///     adds to `selectedCards`; a master-deck card, so its ordinal is its index in
///     `master_deck`); null otherwise.
/// - `ui`: the overlay buttons and the screen swap, which no state holds:
///   `proceed_hidden` (`AbstractDungeon.overlayMenu.proceedButton.isHidden`, private:
///   J:ui/buttons/ProceedButton.java:51), `cancel_hidden` (`overlayMenu.cancelButton.isHidden`,
///   J:ui/buttons/CancelButton.java:32) and `screen_swap` (`AbstractDungeon.screenSwap`,
///   J:dungeons/AbstractDungeon.java:221; the engine never sets it: a state with it set is
///   refused). Needed at every state outside the map between rooms and a fight's turn (there the
///   reader keeps what `DungeonMapScreen.open` leaves and a new overlay's).
/// - `shop_seen`: in a shop room, whether the shop screen has been the current screen since the
///   room was entered (not Java: the mod can keep it, one flag a room; the engine's
///   `Shop::screen_opened`, which tells the determinizer and the world signature that the stock
///   is public); null elsewhere. The mod sends it at every state in a shop room (absent is an
///   older mod's). Read wherever a stock is loaded and the state does not say it itself (the
///   screen SHOP, or behind the current one, says "seen"): in the merchant's room, and between
///   rooms when `screens.shop` comes. Absent or null there: the hints' ([`hints`]), else "not
///   seen", named in [`Loaded::approximate`] as `shop.seen`.
/// - `campfire_hide_timer`: in a rest room, `campfireUI.hideStuffTimer` (private,
///   J:rooms/CampfireUI.java:38) as a float's bits (`"0x%08x"`): 0.5 until an option is
///   clicked, then counting down until `hidden` turns true (:132-136). Read between the two
///   (the Smith's and Toke's grids open there; without it such a state is refused); null
///   outside a rest room.
/// - `courier_counter`: not Java (the game's Courier restock picks with unseeded `MathUtils`,
///   R-COURIER): the draws the engine's stand-in stream has made on this floor. The mod leaves
///   it out (0: the floor's start; the bridge resyncs each pick as it sees it).
pub fn extras(g: &Game) -> Value {
    let o = &g.colorless_order;
    let grid = &g.ui.grid;
    let hand = &g.ui.hand_select;
    let cr = &g.ui.card_reward;
    let rw = &g.ui.combat_reward;
    let br = &g.ui.boss_relic;
    let side = crate::canonical::dump::side_lists(g);
    let in_shop = g.room.class == RoomClass::ShopRoom;
    let mut combat_reward = vec![
        ("has_taken_all", Value::Bool(rw.has_taken_all)),
        ("label_override", Value::Bool(rw.label_override)),
        ("mug", Value::Bool(rw.mug)),
        ("smoke", Value::Bool(rw.smoke)),
    ];
    if let (Some(items), Some(slots)) = (side.rewards, side.room_slots) {
        combat_reward.push(("rewards", items));
        combat_reward.push(("room_slots", slots));
    }
    let mut screens = vec![("cards", Value::Arr(side.cards))];
    if let Some(shop) = side.shop {
        screens.push(("shop", shop));
    }
    Value::obj([
        (
            "campfire_hide_timer",
            Value::opt(g.room.campfire.as_ref(), |c| {
                Value::f32(f32::from_bits(c.hide_stuff_timer))
            }),
        ),
        (
            "courier_counter",
            Value::Int(g.rng.logic_unseeded.counter as i64),
        ),
        (
            "shop_seen",
            Value::opt(g.room.shop.filter(|_| in_shop), |s| {
                Value::Bool(s.screen_opened)
            }),
        ),
        (
            "ui",
            Value::obj([
                ("cancel_hidden", Value::Bool(g.ui.cancel_button.hidden)),
                ("proceed_hidden", Value::Bool(g.ui.proceed.hidden)),
                ("screen_swap", Value::Bool(g.ui.screen_swap)),
            ]),
        ),
        (
            "last_combat_metric_key",
            Value::opt(g.last_combat_metric_key, |e| Value::str(e.java_id())),
        ),
        (
            "colorless_pool",
            // Always the list, as the mod writes it: the pool's order, which is the built one
            // until a shuffle (the reader tells the two apart by comparing).
            Value::Arr(if o.shuffled {
                o.ids[..o.len as usize]
                    .iter()
                    .map(|c| Value::str(c.java_id()))
                    .collect()
            } else {
                card_pool(g, CardPool::Colorless)
                    .map(|c| Value::str(c.java_id()))
                    .collect()
            }),
        ),
        (
            "map_rooms",
            Value::Arr(
                g.map
                    .rows()
                    .iter()
                    .map(|row| {
                        Value::Arr(
                            row.iter()
                                .map(|n| Value::opt(n.room, |c| Value::str(c.java_class())))
                                .collect(),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "relic_statics",
            Value::obj([
                (
                    "CentennialPuzzle.usedThisCombat",
                    Value::Bool(g.relic_statics.centennial_puzzle_used_this_combat),
                ),
                (
                    "OrangePellets.ATTACK",
                    Value::Bool(g.relic_statics.orange_pellets_attack),
                ),
                (
                    "OrangePellets.POWER",
                    Value::Bool(g.relic_statics.orange_pellets_power),
                ),
                (
                    "OrangePellets.SKILL",
                    Value::Bool(g.relic_statics.orange_pellets_skill),
                ),
            ]),
        ),
        (
            "relic_pulse",
            Value::Arr(
                g.player
                    .relics
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.pulse && reads_pulse(r.id))
                    .map(|(i, _)| Value::Int(i as i64))
                    .collect(),
            ),
        ),
        (
            "screens",
            Value::obj(
                screens.into_iter().chain([
                    (
                        "grid",
                        Value::obj([
                            ("any_number", Value::Bool(grid.any_number)),
                            ("can_cancel", Value::Bool(grid.can_cancel)),
                            (
                                "card_select_amount",
                                Value::Int(grid.card_select_amount as i64),
                            ),
                            ("confirm_disabled", Value::Bool(grid.confirm_disabled)),
                            ("confirm_hidden", Value::Bool(grid.confirm_hidden)),
                            ("confirm_screen_up", Value::Bool(grid.confirm_screen_up)),
                            ("for_clarity", Value::Bool(grid.for_clarity)),
                            ("for_purge", Value::Bool(grid.for_purge)),
                            ("for_transform", Value::Bool(grid.for_transform)),
                            ("for_upgrade", Value::Bool(grid.for_upgrade)),
                            // A master-deck card's ordinal is its index (§5.1 step 1).
                            (
                                "hovered",
                                Value::opt(
                                    grid.hovered_deck.filter(|_| grid.confirm_screen_up),
                                    |i| Value::Int(i as i64),
                                ),
                            ),
                            (
                                "is_just_for_confirming",
                                Value::Bool(grid.is_just_for_confirming),
                            ),
                            ("num_cards", Value::Int(grid.num_cards as i64)),
                            (
                                "ritual_anim_timer",
                                Value::f32(f32::from_bits(grid.ritual_anim_timer)),
                            ),
                            (
                                "selected_count",
                                Value::Int((grid.selected.len() + grid.deck_selected.len()) as i64),
                            ),
                        ]),
                    ),
                    (
                        "hand_select",
                        Value::obj([
                            ("any_number", Value::Bool(hand.any_number)),
                            ("can_pick_zero", Value::Bool(hand.can_pick_zero)),
                            ("confirm_disabled", Value::Bool(hand.button_disabled)),
                            ("for_transform", Value::Bool(hand.for_transform)),
                            ("for_upgrade", Value::Bool(hand.for_upgrade)),
                            (
                                "num_cards_to_select",
                                Value::Int(hand.num_cards_to_select as i64),
                            ),
                            ("up_to", Value::Bool(hand.up_to)),
                            (
                                "were_cards_retrieved",
                                Value::Bool(hand.were_cards_retrieved),
                            ),
                        ]),
                    ),
                    (
                        "card_reward",
                        Value::obj([
                            ("choose_one", Value::Bool(cr.choose_one)),
                            ("codex", Value::Bool(cr.codex)),
                            ("discovery", Value::Bool(cr.discovery_mode)),
                            ("draft", Value::Bool(cr.draft)),
                            // The item the open screen was opened from (stale once it is closed).
                            (
                                "r_item",
                                Value::opt(
                                    cr.r_item
                                        .filter(|_| g.ui.screen == CurrentScreen::CardReward),
                                    |i| Value::Int(i as i64),
                                ),
                            ),
                            ("skip_hidden", Value::Bool(cr.skip_hidden)),
                            ("skippable", Value::Bool(cr.skippable)),
                        ]),
                    ),
                    ("combat_reward", Value::obj(combat_reward)),
                    (
                        "boss_relic",
                        Value::obj([
                            ("cancel_hidden", Value::Bool(br.cancel_hidden)),
                            ("is_done", Value::Bool(br.is_done)),
                        ]),
                    ),
                ]),
            ),
        ),
    ])
}

/// A side value's key, if it is there and not null (a writer may leave a key out or write null:
/// the bridge's agent fills a key the mod left out back as null).
fn side_value<'a>(x: &'a Value, k: &str) -> Option<&'a Value> {
    x.get(k).filter(|v| !v.is_null())
}

/// [`extras`]' values written over a game whose `ui` is loaded. A key that is absent leaves what
/// a run just built to this act holds (no encounter yet, the built pool order, new screens).
fn load_extras(g: &mut Game, x: &Value, scope: Scope) -> Res<()> {
    match side_value(x, "ui") {
        Some(v) => {
            let at = |e: LoadError| e.at("ui");
            g.ui.proceed.hidden = boolean(v, "proceed_hidden").map_err(at)?;
            g.ui.cancel_button.hidden = boolean(v, "cancel_hidden").map_err(at)?;
            // `AbstractDungeon.screenSwap`: set while the top panel swaps one screen for another
            // (J:ui/panels/TopPanel.java:659-888), which the engine never does.
            if boolean(v, "screen_swap").map_err(at)? {
                return Err(at(LoadError::unsupported("a screen swap in progress")));
            }
        }
        // The map between rooms and a fight's turn: what `DungeonMapScreen.open` leaves
        // ([`load_ui`]) and a new overlay's. A room's decision reads the buttons.
        None if scope.at_room() => {
            return Err(LoadError::unsupported(
                "the side value `ui` (the Proceed and cancel buttons) is absent",
            ));
        }
        None => {}
    }
    g.last_combat_metric_key = match x.get("last_combat_metric_key").unwrap_or(&Value::Null) {
        Value::Null => None,
        v => Some(
            constant(as_str(v)?, EncounterId::from_java_id, "encounter key")
                .map_err(|e| e.at("last_combat_metric_key"))?,
        ),
    };
    if let Some(pool) = x.get("colorless_pool")
        && !pool.is_null()
    {
        let ids = as_arr(pool)
            .and_then(|l| {
                l.iter()
                    .map(|id| constant(as_str(id)?, CardId::from_java_id, "card id"))
                    .collect::<Res<Vec<CardId>>>()
            })
            .map_err(|e| e.at("colorless_pool"))?;
        if ids.len() > g.colorless_order.ids.len() {
            return Err(LoadError::bad("more cards than the colorless pool").at("colorless_pool"));
        }
        // The mod writes the pool's order whatever it is: the built order is no shuffle (the
        // engine's flag says one happened, which the world signature reads).
        if !card_pool(g, CardPool::Colorless).eq(ids.iter().copied()) {
            let o = &mut g.colorless_order;
            o.ids[..ids.len()].copy_from_slice(&ids);
            o.len = ids.len() as u8;
            o.shuffled = true;
        }
    }
    // The current `?` node holds the room its roll made, whatever else is known of the map.
    let (cx, cy) = g.curr_map_node;
    if g.map
        .get(cx, cy)
        .is_some_and(|n| n.room == Some(RoomClass::EventRoom))
        && matches!(
            g.room.class,
            RoomClass::MonsterRoom
                | RoomClass::MonsterRoomElite
                | RoomClass::ShopRoom
                | RoomClass::TreasureRoom
        )
    {
        g.map.node_mut(cx, cy).room = Some(g.room.class);
    }
    if let Some(rows) = x.get("map_rooms") {
        let at = |e: LoadError| e.at("map_rooms");
        let rows = as_arr(rows).map_err(at)?;
        if rows.len() != g.map.rows().len() {
            return Err(at(LoadError::bad("the map has other rows than the seed's")));
        }
        // A node may differ from the seed's map only as a `?` node entered does.
        let mut rolled = Vec::new();
        for (y, (row, mine)) in rows.iter().zip(g.map.rows()).enumerate() {
            let row = as_arr(row).map_err(at)?;
            if row.len() != mine.len() {
                return Err(at(LoadError::bad(
                    "the map has other columns than the seed's",
                )));
            }
            for (v, n) in row.iter().zip(mine) {
                let class = match v {
                    Value::Null => None,
                    v => Some(room_class(as_str(v).map_err(at)?).map_err(at)?),
                };
                if class == n.room {
                    continue;
                }
                let entered = n.room == Some(RoomClass::EventRoom)
                    && g.path_x
                        .iter()
                        .zip(&g.path_y)
                        .any(|(&px, &py)| (px, py) == (n.x, n.y));
                match class {
                    Some(c) if entered => rolled.push((n.x, y as i32, c)),
                    _ => {
                        return Err(at(LoadError::bad(format!(
                            "node ({}, {y}) holds {class:?}, the seed's map {:?}",
                            n.x, n.room
                        ))));
                    }
                }
            }
        }
        for (x, y, c) in rolled {
            g.map.node_mut(x, y).room = Some(c);
        }
    }
    if let Some(v) = x.get("relic_statics") {
        let at = |e: LoadError| e.at("relic_statics");
        let st = &mut g.relic_statics;
        st.centennial_puzzle_used_this_combat =
            boolean(v, "CentennialPuzzle.usedThisCombat").map_err(at)?;
        st.orange_pellets_attack = boolean(v, "OrangePellets.ATTACK").map_err(at)?;
        st.orange_pellets_power = boolean(v, "OrangePellets.POWER").map_err(at)?;
        st.orange_pellets_skill = boolean(v, "OrangePellets.SKILL").map_err(at)?;
    }
    if let Some(v) = x.get("relic_pulse") {
        for i in as_arr(v).map_err(|e| e.at("relic_pulse"))? {
            let i = as_i32(i).map_err(|e| e.at("relic_pulse"))?;
            let r = usize::try_from(i)
                .ok()
                .and_then(|i| g.player.relics.get_mut(i))
                .ok_or_else(|| LoadError::bad(format!("no relic {i}")).at("relic_pulse"))?;
            if reads_pulse(r.id) {
                r.pulse = true;
            }
        }
    }
    let Some(sc) = side_value(x, "screens") else {
        return Ok(());
    };
    if let Some(v) = side_value(sc, "grid") {
        let at = |e: LoadError| e.at("screens.grid");
        let s = &mut g.ui.grid;
        s.any_number = boolean(v, "any_number").map_err(at)?;
        s.can_cancel = boolean(v, "can_cancel").map_err(at)?;
        s.card_select_amount = int(v, "card_select_amount").map_err(at)?;
        s.confirm_disabled = boolean(v, "confirm_disabled").map_err(at)?;
        s.confirm_hidden = boolean(v, "confirm_hidden").map_err(at)?;
        s.confirm_screen_up = boolean(v, "confirm_screen_up").map_err(at)?;
        s.for_clarity = boolean(v, "for_clarity").map_err(at)?;
        s.for_purge = boolean(v, "for_purge").map_err(at)?;
        s.for_transform = boolean(v, "for_transform").map_err(at)?;
        s.for_upgrade = boolean(v, "for_upgrade").map_err(at)?;
        s.is_just_for_confirming = boolean(v, "is_just_for_confirming").map_err(at)?;
        s.num_cards = int(v, "num_cards").map_err(at)?;
        s.ritual_anim_timer = float(v, "ritual_anim_timer").map_err(at)?.to_bits();
    }
    if let Some(v) = side_value(sc, "hand_select") {
        hand_select_flags(g, v).map_err(|e| e.at("screens.hand_select"))?;
    }
    if let Some(v) = side_value(sc, "card_reward") {
        let at = |e: LoadError| e.at("screens.card_reward");
        let s = &mut g.ui.card_reward;
        s.choose_one = boolean(v, "choose_one").map_err(at)?;
        s.codex = boolean(v, "codex").map_err(at)?;
        s.discovery_mode = boolean(v, "discovery").map_err(at)?;
        s.draft = boolean(v, "draft").map_err(at)?;
        s.skip_hidden = boolean(v, "skip_hidden").map_err(at)?;
        s.skippable = boolean(v, "skippable").map_err(at)?;
    }
    if let Some(v) = side_value(sc, "combat_reward") {
        let at = |e: LoadError| e.at("screens.combat_reward");
        let s = &mut g.ui.combat_reward;
        s.has_taken_all = boolean(v, "has_taken_all").map_err(at)?;
        s.label_override = boolean(v, "label_override").map_err(at)?;
        s.mug = boolean(v, "mug").map_err(at)?;
        s.smoke = boolean(v, "smoke").map_err(at)?;
    }
    if let Some(v) = side_value(sc, "boss_relic") {
        let at = |e: LoadError| e.at("screens.boss_relic");
        let s = &mut g.ui.boss_relic;
        s.cancel_hidden = boolean(v, "cancel_hidden").map_err(at)?;
        s.is_done = boolean(v, "is_done").map_err(at)?;
    }
    Ok(())
}

/// A loaded state: the game, and the state's orphaned cards (canonical_state.md §5.4) as the
/// loaded game's card objects, for the orphan registry of whatever dumps it next
/// ([`crate::canonical::dump::OrphanRegistry::seeded`]).
#[derive(Debug)]
pub struct Loaded {
    pub game: Game,
    pub orphans: Vec<CardRef>,
    /// Not Java: the determinizer's records that could not be rebuilt from the state (by field:
    /// `det.monster`, `det.elite`, `det.boss`) and are a new act's instead; empty for every
    /// state a played run reaches. Also `monsters.know` (the moves each monster was seen to
    /// make, rebuilt from its `move_history` where no replica stood in the same fight),
    /// `know.draw` (a replica's known draw-pile cards that could not be carried over) and
    /// `shop.seen` (a merchant's room with nothing to say whether its stock was shown: taken
    /// as not shown) and `rewards.hidden` (a fight in a combat event's room over the relic or
    /// gold the event drew before it, with no replica in the room to say how: the determinizer
    /// takes them for shown), and `event.labels` (an event's page whose label numbers were
    /// rebuilt from a value its potion verbs can move: `events::Relabelled::LiveValue`; for
    /// Face Trader also the touch's HP loss, the static the page's logic reads).
    pub approximate: Vec<&'static str>,
    /// Not Java: whether the hints of [`load_with`] held a fight's monsters (a replica stood in
    /// the state's fight at its turn, so its per-fight bookkeeping was carried over).
    pub same_fight: bool,
}

/// A game at the state `state`, of the run `run` is a game of: its seed, class, ascension,
/// content mask, final-act setting and engine configuration (`run` may stand anywhere in that
/// run; nothing else of it is read). `extra` is [`extras`]' object for the same moment.
///
/// The loaded game dumps `state` again byte for byte (with the registry of [`Loaded::orphans`])
/// and plays on as the game that wrote it does. What it does not
/// carry over is the engine's own bookkeeping outside Java's state: card and monster handles
/// are renumbered, the public-knowledge tracker knows nothing of the draw pile, the env's
/// tallies and the determinizer's records are those of a run just built to this act.
pub fn load(run: &Game, state: &Value, extra: &Value) -> Res<Loaded> {
    load_with(run, state, extra, &Value::Null)
}

/// Whether `replica` stands in the room `state` is in at the same point of its fight: the same
/// act, floor and map node, the room in the same phase in both (a fight under way, or over),
/// the same monsters at the same list positions and the same turn count (so no monster has
/// taken a turn since). True too of a room without monsters.
pub fn same_fight(replica: &Game, state: &Value) -> bool {
    let at = || -> Res<bool> {
        let run = key(state, "run")?;
        let mons = array(state, "monsters")?;
        Ok(
            replica.room.phase.java_name() == string(key(state, "room")?, "phase")?
                && replica.act_num == int(run, "act")?
                && replica.floor_num == int(run, "floor")?
                && replica.curr_map_node == pair(key(run, "curr_map_node")?)?
                && replica.am.turn == int(key(state, "am")?, "turn")?
                && replica.mons.list.len() == mons.len()
                && replica
                    .mons
                    .list
                    .iter()
                    .zip(mons)
                    .all(|(m, r)| r.get("id").and_then(Value::as_str) == Some(m.id.java_id())),
        )
    };
    at().unwrap_or(false)
}

/// Whether what `replica` knows of its draw pile is still what the player knows of `state`'s:
/// the piles are the state's (the draw pile, the discard pile and the exhaust pile card for
/// card, the hand as a set of cards: a deselect only reorders it) AND no shuffle or random
/// insert has happened since (`shuffleRng` and `cardRandomRng` stand where the replica's do:
/// every shuffle of the pile draws the first, every random spot the second). Equal piles alone
/// would not do: a pile shuffled since can come out in the same order by chance, and the
/// replica's knowledge would then be a fact the player never learned.
fn same_piles(replica: &Game, state: &Value) -> Option<bool> {
    let cards = state.get("cards")?.as_array()?;
    let player = state.get("player")?;
    let run = state.get("run")?;
    if run.get("floor")?.as_i64()? != replica.floor_num as i64
        || run.get("act")?.as_i64()? != replica.act_num as i64
    {
        return Some(false);
    }
    let rng = state.get("rng")?;
    for (name, r) in [
        ("shuffleRng", &replica.rng.shuffle),
        ("cardRandomRng", &replica.rng.card_random),
    ] {
        let (s0, s1) = r.state();
        let now = rng.get(name)?.as_array()?;
        let same = now.len() == 3
            && now[0].as_i64()? == s0
            && now[1].as_i64()? == s1
            && now[2].as_i64()? == r.counter as i64;
        if !same {
            return Some(false);
        }
    }
    type Sig<'a> = (&'a str, i64, i64, i64, i64);
    let of_state = |o: &Value| -> Option<Sig<'_>> {
        let r = cards.get(usize::try_from(o.as_i64()?).ok()?)?;
        Some((
            r.get("id")?.as_str()?,
            r.get("times_upgraded")?.as_i64()?,
            r.get("misc")?.as_i64()?,
            r.get("cost")?.as_i64()?,
            r.get("cost_for_turn")?.as_i64()?,
        ))
    };
    let of_replica = |c: &CardRef| -> Sig<'_> {
        let c = &replica.cards[*c];
        (
            c.id.java_id(),
            c.times_upgraded as i64,
            c.misc as i64,
            c.cost as i64,
            c.cost_for_turn as i64,
        )
    };
    for (name, mine, ordered) in [
        ("draw", &replica.player.draw, true),
        ("discard", &replica.player.discard, true),
        ("exhaust", &replica.player.exhaust, true),
        ("hand", &replica.player.hand, false),
    ] {
        let pile = player.get(name)?.as_array()?;
        if pile.len() != mine.len() {
            return Some(false);
        }
        let mut a = pile.iter().map(of_state).collect::<Option<Vec<_>>>()?;
        let mut b: Vec<Sig<'_>> = mine.iter().map(of_replica).collect();
        if !ordered {
            a.sort_unstable();
            b.sort_unstable();
        }
        if a != b {
            return Some(false);
        }
    }
    Some(true)
}

/// How `replica`'s path through the act relates to `state`'s: `Some(true)` the same nodes (it
/// stands in the state's room), `Some(false)` fewer of the same (it stopped following some
/// rooms ago), `None` another act or other nodes.
fn path_behind(replica: &Game, state: &Value) -> Option<bool> {
    let run = state.get("run")?;
    if run.get("act")?.as_i64()? != replica.act_num as i64 {
        return None;
    }
    let path = run.get("path")?.as_array()?;
    let mine = replica.path_x.iter().zip(&replica.path_y);
    if replica.path_x.len() > path.len() {
        return None;
    }
    for ((&x, &y), p) in mine.zip(path) {
        if pair(p).ok()? != (x, y) {
            return None;
        }
    }
    Some(replica.path_x.len() == path.len())
}

/// Not Java: what a game that has followed the writer of `state` until lately (`replica`: the
/// bridge's shadow when it lost track) still knows that the state does not hold and the env
/// reads, for [`load_with`]. Only where the replica provably still describes the state, so that
/// nothing reaches the env that the player has not seen:
///
/// - `monsters` (else null): while it stands in the same room at the same turn of its fight
///   ([`same_fight`]), per monster in list order its `know` (`last_moves`, `turns_taken`,
///   `suicide_hp`, `hits`) and `rank`, its place in creation order (the monsters' handles'
///   order, which the env's `spawn` column reads); `hits_stale` says a monster's HP has
///   changed since (the hit counts are then short);
/// - `draw_known` (else null): while the piles are the state's and nothing was shuffled since
///   ([`same_piles`]), the offsets from the top of the cards whose place is known;
///   `draw_forgotten` says the replica knew some and they are dropped;
/// - `potion_roll` (else null): while its path through the act is the state's or a part of
///   it, the hidden potion roll's `[delta, chance]`;
/// - `card_roll` (else null): likewise, while the state's `cardBlizzRandomizer` is a value the
///   record's hidden draws can leave (`know::HiddenCardRoll::can_leave`: public facts alone, the
///   replica's own counters not compared), the hidden card rarities' record as `[start, n, rare,
///   uncommon, shown, ...]`, one quadruple per hidden draw. (A replica that stopped following
///   before a shown COMMON or RARE whose counter the record can still leave carries its record
///   as it was: the counter then shown is an older public value, never a hidden one.)
///   `card_roll_dropped` says the replica held one it could not carry over, or the state holds a
///   Cauldron or Calling Bell the replica does not (a hidden draw it never saw);
/// - `rejected` (else null): likewise (any act before the state's counts as a part), the
///   relic keys a pool draw dropped unseen; `rejected_stale` says the replica stopped following
///   before the state's room (later drops are missing);
/// - `rewards_hidden` (else null): while it stands in the state's room, per item of its
///   room's reward list the item's kind (and relic) and how its part was drawn while no
///   reward screen has shown it (`RewardItem::hidden`: a combat event's relic or gold, drawn
///   before its fight, which the determinizer redraws until the reward screen); null as well
///   when its room is complete and the state's is not (its reward screen has shown what the
///   state's player has yet to see);
/// - `match_seen` (else null): while it stands in the state's room at Match and Keep's board with
///   as many cards on it (they leave in pairs, the others keep their order) and is not ahead of
///   the state (the board's `ahead_of`), per card whether the player has seen its face;
///   `match_seen_stale` says cards were turned since;
/// - `same_room`: whether it stands in the state's room (its path through the act is the
///   state's, and the floor: the boss's chest shares its node with the boss), where what a
///   caller remembers of the room still describes it (the env's skip memory);
/// - `shop_seen`: true while it stands in the state's room (its path is the state's) and has
///   seen the shop screen open there: the stock was shown, and stays shown (read where the side
///   value `shop_seen` is absent).
///
/// A value, not a borrow of the replica, so that every copy of an adopted episode (the
/// bridge's worker processes, a rebuilt env) loads the same state with the same hints.
pub fn hints(replica: &Game, state: &Value) -> Value {
    let fight = same_fight(replica, state);
    let monsters = if fight {
        let mut by_age: Vec<usize> = (0..replica.mons.list.len()).collect();
        by_age.sort_by_key(|&k| replica.mons.list[k].r);
        let record = |(k, m): (usize, &crate::monsters::Monster)| {
            let rank = by_age.iter().position(|&j| j == k).unwrap_or(k);
            let ints = |l: &mut dyn Iterator<Item = i64>| Value::Arr(l.map(Value::Int).collect());
            Value::obj([
                ("hits", ints(&mut m.know.hits.iter().map(|&h| h as i64))),
                (
                    "last_moves",
                    ints(&mut m.know.last_moves.iter().map(|&b| b as i64)),
                ),
                ("rank", Value::Int(rank as i64)),
                ("rolled_seen", Value::Bool(m.know.rolled_seen)),
                ("suicide_hp", Value::Int(m.know.suicide_hp as i64)),
                ("turns_taken", Value::Int(m.know.turns_taken as i64)),
            ])
        };
        Value::Arr(replica.mons.list.iter().enumerate().map(record).collect())
    } else {
        Value::Null
    };
    // A monster's HP only falls in the player's turn: equal HP, no hit since.
    let hits_stale = fight
        && state
            .get("monsters")
            .and_then(Value::as_array)
            .is_none_or(|l| {
                l.iter()
                    .zip(&replica.mons.list)
                    .any(|(r, m)| r.get("hp").and_then(Value::as_i64) != Some(m.c.hp as i64))
            });
    let knows = !replica.know.draw.is_empty();
    let carried = knows && same_piles(replica, state).unwrap_or(false);
    let behind = path_behind(replica, state);
    let earlier_act = state
        .get("run")
        .and_then(|r| r.get("act"))
        .and_then(Value::as_i64)
        .is_some_and(|a| (replica.act_num as i64) < a);
    // In the state's room: the same path through the act, and the floor (the boss's chest
    // shares its node with the boss).
    let in_room = behind == Some(true)
        && state
            .get("run")
            .and_then(|r| r.get("floor"))
            .and_then(Value::as_i64)
            == Some(replica.floor_num as i64);
    // The hidden card rarities, on public facts alone: on the state's path in the same act, the
    // state's counter one the record's hidden draws can leave.
    let blizz = state
        .get("run")
        .and_then(|r| r.get("card_blizz_randomizer"))
        .and_then(Value::as_i64)
        .and_then(|c| i32::try_from(c).ok());
    let card_roll = replica
        .know
        .card_roll
        .filter(|r| behind.is_some() && blizz.is_some_and(|c| r.can_leave(c)));
    // A Cauldron or a Calling Bell the state holds and the replica does not: a hidden draw the
    // replica never saw (bought or taken since it stopped following).
    let state_holds = |id: RelicId| {
        state
            .get("player")
            .and_then(|p| p.get("relics"))
            .and_then(Value::as_array)
            .is_some_and(|l| {
                l.iter()
                    .any(|r| r.get("id").and_then(Value::as_str) == Some(id.java_id()))
            })
    };
    // Match and Keep's board: its size, the tries left and the card lying face up.
    let board = state
        .get("room")
        .and_then(|r| r.get("event"))
        .and_then(|e| e.get("f"))
        .and_then(|f| {
            let cards = f.get("cards").and_then(Value::as_array)?;
            let up = f.get("chosenCard").filter(|c| !c.is_null());
            Some((
                cards.len(),
                f.get("attemptCount").and_then(Value::as_i64)?,
                up.and_then(|c| cards.iter().position(|x| x == c)),
            ))
        });
    let seen = match replica.room.event.as_deref().map(|e| &e.data) {
        Some(EventData::MatchAndKeep(f))
            if in_room
                && board.is_some_and(|(n, tries, up)| {
                    n == f.revealed.len() && !f.ahead_of(tries, up)
                }) =>
        {
            Some(f)
        }
        _ => None,
    };
    // The replica's reward screen has shown the rewards, the state's not yet.
    let shown_ahead = replica.room.phase == RoomPhase::Complete
        && state
            .get("room")
            .and_then(|r| r.get("phase"))
            .and_then(Value::as_str)
            != Some(RoomPhase::Complete.java_name());
    let unseen_draw = [RelicId::Cauldron, RelicId::CallingBell]
        .into_iter()
        .any(|id| state_holds(id) && !crate::characters::abstract_player::has_relic(replica, id));
    Value::obj([
        (
            "card_roll",
            match card_roll {
                Some(r) => {
                    let mut v = vec![Value::Int(r.start as i64)];
                    for d in r.draws() {
                        v.push(Value::Int(d.n as i64));
                        v.push(Value::Int(d.rare as i64));
                        v.push(Value::Int(d.uncommon as i64));
                        v.push(Value::Int(d.shown as i64));
                    }
                    Value::Arr(v)
                }
                None => Value::Null,
            },
        ),
        (
            "card_roll_dropped",
            Value::Bool(card_roll.is_none() && (replica.know.card_roll.is_some() || unseen_draw)),
        ),
        ("draw_forgotten", Value::Bool(knows && !carried)),
        (
            "draw_known",
            if carried {
                Value::Arr(
                    replica
                        .know
                        .draw
                        .entries()
                        .iter()
                        .map(|&(_, off)| Value::Int(off as i64))
                        .collect(),
                )
            } else {
                Value::Null
            },
        ),
        ("hits_stale", Value::Bool(hits_stale)),
        ("monsters", monsters),
        (
            "match_seen",
            Value::opt(seen, |f| {
                Value::Arr(f.revealed.iter().map(|&r| Value::Bool(r)).collect())
            }),
        ),
        (
            "match_seen_stale",
            Value::Bool(seen.is_none_or(|f| board.is_none_or(|b| b.1 != f.attempt_count as i64))),
        ),
        (
            "potion_roll",
            match replica.know.potion_roll {
                Some(r) if behind.is_some() => Value::Arr(vec![
                    Value::Int(r.delta as i64),
                    Value::Int(r.chance as i64),
                ]),
                _ => Value::Null,
            },
        ),
        (
            "rejected",
            if behind.is_some() || earlier_act {
                Value::Arr(
                    replica
                        .det
                        .rejected
                        .iter()
                        .map(|r| Value::str(r.java_id()))
                        .collect(),
                )
            } else {
                Value::Null
            },
        ),
        ("rejected_stale", Value::Bool(behind != Some(true))),
        (
            "rewards_hidden",
            if in_room && !shown_ahead {
                Value::Arr(replica.room.rewards.iter().map(hidden_hint).collect())
            } else {
                Value::Null
            },
        ),
        ("same_room", Value::Bool(in_room)),
        (
            "shop_seen",
            Value::Bool(behind == Some(true) && replica.room.shop.is_some_and(|s| s.screen_opened)),
        ),
    ])
}

/// One room reward item for the hint `rewards_hidden` ([`hints`]): its type and relic (so that
/// the reader finds the same item) and its hidden draw, null once shown or never hidden.
fn hidden_hint(it: &RewardItem) -> Value {
    let draw = match it.hidden {
        None => Value::Null,
        Some(HiddenDraw::Relic {
            tier,
            tier_rolled,
            kind,
        }) => Value::obj([
            (
                "kind",
                Value::str(match kind {
                    RelicDraw::Plain => "plain",
                    RelicDraw::Screenless => "screenless",
                    RelicDraw::NonCampfire => "non_campfire",
                }),
            ),
            ("tier", Value::str(tier.java_name())),
            ("tier_rolled", Value::Bool(tier_rolled)),
        ]),
        Some(HiddenDraw::Gold { rolled, lo, hi }) => Value::obj([(
            "gold",
            Value::Arr(vec![
                Value::Int(rolled as i64),
                Value::Int(lo as i64),
                Value::Int(hi as i64),
            ]),
        )]),
    };
    Value::obj([
        ("draw", draw),
        (
            "relic",
            Value::opt(it.relic.as_ref(), |r| Value::str(r.id.java_id())),
        ),
        ("type", Value::str(it.ty.java_name())),
    ])
}

/// The name [`Loaded::approximate`] gives a Match and Keep board loaded without all the cards the
/// player has seen on it ([`match_seen`]).
pub const MATCH_SEEN: &str = "event.match_seen";

/// Not Java: the hidden draws of the room's reward items (`RewardItem::hidden`), which no
/// state holds. Only a fight in an event's room and the event's dialog before it can stand over
/// such items (a combat event adds its relic and gold to the room before its fight, Dead
/// Adventurer's gold already at the page whose button starts it; the reward screen shows them,
/// and clears the marks: under it, or a card reward over it, there is nothing to hide). There,
/// each RELIC or GOLD item takes the mark of the hints' item at its place (`rewards_hidden`: a
/// replica's in the same room; the list only grows during a fight), and one the hints do not
/// cover, or that is another item there, stays unmarked: the determinizer
/// then takes its relic or gold for shown, which is named (`rewards.hidden`).
fn rewards_hidden(
    g: &mut Game,
    scope: Scope,
    hints: &Value,
    approximate: &mut Vec<&'static str>,
) -> Res<()> {
    let shown = matches!(
        g.ui.screen,
        CurrentScreen::CombatReward | CurrentScreen::CardReward
    );
    if !(scope == Scope::Fight || scope == Scope::Event && !shown)
        || g.room.class != RoomClass::EventRoom
    {
        return Ok(());
    }
    let known = hints.get("rewards_hidden").and_then(Value::as_array);
    let mut short = false;
    for (i, it) in g.room.rewards.iter_mut().enumerate() {
        if !matches!(it.ty, RewardType::Relic | RewardType::Gold) {
            continue;
        }
        let at = |e: LoadError| e.at(&format!("rewards_hidden[{i}]"));
        let same = |h: &&Value| {
            h.get("type").and_then(Value::as_str) == Some(it.ty.java_name())
                && h.get("relic").and_then(Value::as_str)
                    == it.relic.as_ref().map(|r| r.id.java_id())
        };
        let Some(h) = known.and_then(|l| l.get(i)).filter(same) else {
            short = true;
            continue;
        };
        it.hidden = match key(h, "draw").map_err(at)? {
            Value::Null => None,
            d => Some(match (it.ty, d.get("gold")) {
                (RewardType::Gold, Some(v)) => match as_arr(v).map_err(at)? {
                    [rolled, lo, hi] => HiddenDraw::Gold {
                        rolled: as_i32(rolled).map_err(at)?,
                        lo: as_i32(lo).map_err(at)?,
                        hi: as_i32(hi).map_err(at)?,
                    },
                    _ => return Err(at(LoadError::bad("not [rolled, lo, hi]"))),
                },
                (RewardType::Relic, None) => HiddenDraw::Relic {
                    tier: constant(
                        string(d, "tier").map_err(at)?,
                        RelicTier::from_java_name,
                        "RelicTier",
                    )
                    .map_err(at)?,
                    tier_rolled: boolean(d, "tier_rolled").map_err(at)?,
                    kind: match string(d, "kind").map_err(at)? {
                        "plain" => RelicDraw::Plain,
                        "screenless" => RelicDraw::Screenless,
                        "non_campfire" => RelicDraw::NonCampfire,
                        other => {
                            return Err(at(LoadError::bad(format!("no relic draw {other:?}"))));
                        }
                    },
                },
                _ => return Err(at(LoadError::bad("a draw of another kind of item"))),
            }),
        };
    }
    if short {
        approximate.push("rewards.hidden");
    }
    Ok(())
}

/// Not Java: the cards of Match and Keep's board the player has seen and that lie face down again
/// (`revealed`: the env's memory of the board), which no state holds: the hints' (`match_seen`),
/// beside the one the state shows face up. Without them, or with a card turned since, the board
/// is remembered short, which is named ([`MATCH_SEEN`]): never a card the player has not seen.
fn match_seen(g: &mut Game, hints: &Value, approximate: &mut Vec<&'static str>) -> Res<()> {
    let Some(EventData::MatchAndKeep(f)) = g.room.event.as_deref_mut().map(|e| &mut e.data) else {
        return Ok(());
    };
    if !f.board_up() {
        return Ok(());
    }
    let known = hints.get("match_seen").and_then(Value::as_array);
    if let Some(l) = known.filter(|l| l.len() == f.revealed.len()) {
        for (r, h) in f.revealed.iter_mut().zip(l) {
            *r |= h
                .as_bool()
                .ok_or_else(|| LoadError::bad("not a flag").at("match_seen"))?;
        }
    }
    if hints.get("match_seen_stale").and_then(Value::as_bool) != Some(false) {
        approximate.push(MATCH_SEEN);
    }
    Ok(())
}

/// [`load`] with `hints` ([`hints`]' value for the same state, or null for none): the env's
/// bookkeeping a replica still knew. The loaded game's Java state is `state`'s alone either
/// way. Without a fight's hints, a monster's `know` is rebuilt from its dumped `move_history`
/// (every move it set, the last one not made yet), which is right for a monster that sets one
/// move a turn and names moves that were set and replaced for the others (a Writhing Mass hit,
/// a mode shift): intents the player saw, unless Runic Dome hides them, so under the Dome the
/// moves are left unknown; the turn count is capped at the fight's (`am.turn - 1`). Nothing is
/// known of the draw pile. Knowledge is dropped, never invented; what was is named in
/// `Loaded::approximate`.
pub fn load_with(run: &Game, state: &Value, extra: &Value, hints: &Value) -> Res<Loaded> {
    let format = key(state, "format")?.as_i64();
    if format != Some(FORMAT) {
        return Err(LoadError::unsupported(format!(
            "format {format:?}, this reader's is {FORMAT}"
        )));
    }
    let scope = in_scope(state)?;
    let run_v = key(state, "run")?;
    let act = int(run_v, "act").map_err(|e| e.at("run"))?;
    let ascension = int(run_v, "ascension").map_err(|e| e.at("run"))?;
    if ascension != run.ascension_level {
        return Err(LoadError::bad(format!(
            "ascension {ascension}, the run's is {}",
            run.ascension_level
        ))
        .at("run.ascension"));
    }
    let final_act = run_v.get("final_act");
    if final_act.is_some() != run.final_act.available {
        return Err(LoadError::bad("the final act's setting is not the run's").at("run.final_act"));
    }
    // The run's start, then the acts' constructors up to the state's: the map, the act's
    // chances and the pools are theirs; every list, stream and counter they leave is
    // overwritten below.
    let mut g = crate::dungeons::new_run_as(
        run.player.class,
        run.seed,
        run.ascension_level,
        run.content_mask.as_ref(),
        TraceOpts::default(),
        FinalAct {
            available: run.final_act.available,
            ..FinalAct::default()
        },
    );
    g.cfg = run.cfg.clone();
    if !(1..=4).contains(&act) {
        return Err(LoadError::bad(format!("act {act}")).at("run.act"));
    }
    crate::dungeons::build_acts_through(&mut g, act);
    if let Some(e) = &g.error {
        return Err(LoadError::unsupported(format!(
            "the run could not be built to act {act}: {e:?}"
        )));
    }
    // Whether the act's event list held Colosseum when built (it leaves the list when entered).
    let colosseum_built = g.event_list.contains(&EventId::Colosseum);
    // The act's lists as its constructor rolled them, for the determinizer's records below.
    let built = [
        g.monster_list.clone(),
        g.elite_monster_list.clone(),
        g.boss_list.clone(),
    ];
    let slots = load_cards(&mut g, state)?;
    let side = SideCards::load(&mut g, state, extra).map_err(|e| e.at("(extras).screens"))?;
    let twins = std::cell::RefCell::new(Twins {
        next: g.cards.base + g.cards.len() as u32,
        made: Vec::new(),
    });
    let fight = hints.get("monsters").filter(|m| !m.is_null());
    let mons = load_monsters(&mut g, state, &slots, &twins, fight).map_err(|e| e.at("monsters"))?;
    load_player(&mut g, state, &slots, &mons, &twins).map_err(|e| e.at("player"))?;
    // Not Java (`crate::move_dist`): under Runic Dome the group records the player's beliefs
    // from here on; the moves the state holds were set unseen (`NowSource::Unrecorded` until
    // each monster's next turn).
    crate::move_dist::after_load(&mut g);
    let held = g.player.relics.clone();
    let cx = LoadCx {
        cards: &slots,
        mons: &mons,
        relics: &held,
        twins: &twins,
    };
    load_run(&mut g, run_v).map_err(|e| e.at("run"))?;
    load_rng(&mut g, key(state, "rng")?).map_err(|e| e.at("rng"))?;
    // Not Java (R-COURIER's stream, outside the state: the game's restock is unseeded): the
    // floor's stream as `nextRoomTransition`'s reseed leaves it, then the draws a Courier's
    // restock has made on this floor (the side value `courier_counter`; only that draws on it).
    let restock_draws = match side_value(extra, "courier_counter") {
        Some(n) => as_i32(n)
            .ok()
            .filter(|&n| (0..=100_000).contains(&n))
            .ok_or_else(|| LoadError::bad("not a draw count").at("(extras).courier_counter"))?,
        None => 0,
    };
    g.rng.logic_unseeded = StsRandom::with_counter(
        g.seed.wrapping_add(g.floor_num as i64) ^ 0x5EED_C0DE,
        restock_draws,
    );
    load_room(&mut g, key(state, "room")?, &cx).map_err(|e| e.at("room"))?;
    load_ui(&mut g, key(state, "ui")?).map_err(|e| e.at("ui"))?;
    load_extras(&mut g, extra, scope).map_err(|e| e.at("(extras)"))?;
    let mut screens_approximate = Vec::new();
    load_screens(
        &mut g,
        state,
        extra,
        hints,
        scope,
        &cx,
        &side,
        &mut screens_approximate,
    )?;
    load_am(&mut g, key(state, "am")?, &cx).map_err(|e| e.at("am"))?;
    load_effects(&mut g, key(state, "effects")?).map_err(|e| e.at("effects"))?;
    let orphans = cx
        .cards(key(state, "orphans")?)
        .map_err(|e| e.at("orphans"))?;
    twins.into_inner().push(&mut g);
    // Not Java: the public-knowledge tracker starts with nothing known of the draw pile.
    g.know.draw.reset(g.player.draw.len());
    let mut approximate = rebuild_det(&mut g, &built);
    approximate.append(&mut screens_approximate);
    if fight.is_none() && g.room.phase == RoomPhase::Combat {
        approximate.push("monsters.know");
        rolled_seen_from_screen(&mut g);
    }
    if g.room.phase == RoomPhase::Combat {
        crate::move_dist::first_moves(&mut g);
    }
    apply_hints(&mut g, hints, &mut approximate).map_err(|e| e.at("(hints)"))?;
    rewards_hidden(&mut g, scope, hints, &mut approximate).map_err(|e| e.at("(hints)"))?;
    // The card rarities Neow's THREE_SMALL_POTIONS, Cauldron's purchase or Calling Bell rolled
    // unseen (`crate::know`, `know.card_roll`) come only from a replica's hints: a state loaded
    // without them shows the true `cardBlizzRandomizer` (the hidden draws in it) until the next
    // RARE makes it public. Named where the state shows a hidden draw happened: a held Cauldron
    // or Calling Bell (whether a RARE has shown since is not in the state: named anyway). Neow's
    // option is not in the state: not named. With a replica's hints, `card_roll_dropped` says.
    let replica_said = hints.get("card_roll_dropped").is_some();
    if !replica_said
        && g.know.card_roll.is_none()
        && [RelicId::Cauldron, RelicId::CallingBell]
            .into_iter()
            .any(|id| crate::characters::abstract_player::has_relic(&g, id))
    {
        approximate.push("know.card_roll");
    }
    // Colosseum's first fight rolls a potion the player never sees (`crate::know`): entered in
    // this act with no record of the roll, the env would show the pity counter with the roll
    // in it. The roll's result is not in the state; the gap is named. Not on Colosseum's own
    // pages before that fight (its INTRO and FIGHT pages, J:events/city/Colosseum.java:26-45):
    // the event the room was rolled as has left the list, and its roll is still to come.
    if colosseum_built
        && !g.event_list.contains(&EventId::Colosseum)
        && g.know.potion_roll.is_none()
        && !events::hidden_roll_to_come(&g)
    {
        approximate.push("know.potion_roll");
    }
    // Not Java: an event's dialog in scope has its labels, numbers and port-only fields rebuilt
    // by its class, for the page it stands at, and checked against the state's buttons; a page
    // the class does not rebuild, or buttons other than the state's, refuse the state.
    if scope == Scope::Event {
        let said =
            events::relabel(&mut g).map_err(|why| LoadError::unsupported(why).at("room.event"))?;
        if said == events::Relabelled::LiveValue {
            approximate.push(events::LIVE_LABELS);
        }
        match_seen(&mut g, hints, &mut approximate).map_err(|e| e.at("(hints)"))?;
    }
    // The loaded game must stand at a decision of the kinds in scope as it is: a state with
    // something pending (a death, an escape, a relic's fly-in, a turn ending, a Proceed button
    // still to pop out) would be a game that moves on by itself, which is not the state.
    let kind = if g.player.c.is_dead || g.outcome.is_some() {
        None
    } else {
        crate::settle::decision_now(&g)
    };
    let taken = match (scope, kind) {
        (Scope::Room, Some(k)) => room_kind_in_scope(k),
        (Scope::Event, Some(k)) => event_kind_in_scope(k),
        (Scope::Fight, Some(DecisionKind::CardChoice | DecisionKind::HandSelect)) => {
            g.am.current.is_some()
        }
        (Scope::Between | Scope::Fight, Some(DecisionKind::Map | DecisionKind::CombatTurn)) => true,
        _ => false,
    };
    if !taken {
        return Err(LoadError::unsupported(format!(
            "the state is not at a decision the reader takes ({})",
            kind.map_or("something is pending", |k| k.protocol_name())
        )));
    }
    Ok(Loaded {
        game: g,
        orphans,
        approximate,
        same_fight: fight.is_some(),
    })
}

/// Not Java: the hints' values outside a fight's monsters ([`hints`]): the relic keys dropped
/// unseen, the act's hidden potion roll, the hidden card rarities, the known draw-pile cards; and
/// the names of what the hints say is short.
/// Not Java (`MonsterKnow::rolled_seen`, a fight read without its hints): a base damage rolled
/// at construction is seen where the screen of the loaded state tells it, by the rule a game
/// played here asks whenever an intent's number is computed
/// (`abstract_monster::rolled_told_by_screen`: the rolled attack's intent is drawn, no Runic
/// Dome, and every value of the range would display another number). Asked once the fight, the
/// player and the room are read.
fn rolled_seen_from_screen(g: &mut Game) {
    for k in 0..g.mons.list.len() {
        if crate::monsters::abstract_monster::rolled_told_by_screen(g, &g.mons.list[k]) {
            g.mons.list[k].know.rolled_seen = true;
        }
    }
}

fn apply_hints(g: &mut Game, hints: &Value, approximate: &mut Vec<&'static str>) -> Res<()> {
    if hints.is_null() {
        return Ok(());
    }
    match hints.get("rejected") {
        Some(Value::Null) | None => approximate.push("det.rejected"),
        Some(r) => {
            g.det.rejected = as_arr(r)
                .and_then(|l| l.iter().map(relic_id).collect::<Res<Vec<_>>>())
                .map_err(|e| e.at("rejected"))?;
            if hints.get("rejected_stale").and_then(Value::as_bool) != Some(false) {
                approximate.push("det.rejected");
            }
        }
    }
    if hints.get("hits_stale").and_then(Value::as_bool) == Some(true) {
        approximate.push("monsters.hits");
    }
    if let Some(Value::Arr(r)) = hints.get("potion_roll") {
        let [delta, chance] = r.as_slice() else {
            return Err(LoadError::bad("not [delta, chance]").at("potion_roll"));
        };
        g.know.potion_roll = Some(crate::know::HiddenPotionRoll {
            delta: as_i32(delta).map_err(|e| e.at("potion_roll"))?,
            chance: as_i32(chance).map_err(|e| e.at("potion_roll"))?,
        });
    }
    if let Some(Value::Arr(r)) = hints.get("card_roll") {
        let bad = || LoadError::bad("not [start, n, rare, uncommon, shown, ...]").at("card_roll");
        let Some((start, draws)) = r.split_first() else {
            return Err(bad());
        };
        if draws.is_empty()
            || !draws.len().is_multiple_of(4)
            || draws.len() / 4 > crate::know::HIDDEN_CARD_DRAWS
        {
            return Err(bad());
        }
        let mut k = crate::know::HiddenCardRoll {
            start: as_i32(start).map_err(|e| e.at("card_roll"))?,
            draws: Default::default(),
            len: 0,
        };
        for d in draws.chunks(4) {
            let int = |v: &Value| as_i32(v).map_err(|e| e.at("card_roll"));
            let (n, shown) = (int(&d[0])?, int(&d[3])?);
            if !(1..=u8::MAX as i32).contains(&n) || shown < 0 {
                return Err(bad());
            }
            k.draws[k.len as usize] = crate::know::HiddenCardDraw {
                n: n as u8,
                rare: int(&d[1])?,
                uncommon: int(&d[2])?,
                shown: shown as u32,
            };
            k.len += 1;
        }
        g.know.card_roll = Some(k);
    }
    if hints.get("card_roll_dropped").and_then(Value::as_bool) == Some(true) {
        approximate.push("know.card_roll");
    }
    if hints.get("draw_forgotten").and_then(Value::as_bool) == Some(true) {
        approximate.push("know.draw");
    }
    if let Some(Value::Arr(offs)) = hints.get("draw_known") {
        let pile = &g.player.draw;
        let len = pile.len();
        let mut known = Vec::with_capacity(offs.len());
        let mut last = None;
        for o in offs {
            let off = as_i32(o).map_err(|e| e.at("draw_known"))?;
            let ok = usize::try_from(off).is_ok_and(|o| o < len) && last.is_none_or(|l| off > l);
            if !ok {
                return Err(
                    LoadError::bad("offsets not ascending inside the pile").at("draw_known")
                );
            }
            last = Some(off);
            known.push((pile[len - 1 - off as usize], off as u32));
        }
        g.know.draw = crate::know::DrawKnow::known(len, &known);
    }
    Ok(())
}

/// How many head entries `now` lacks of `built`, if it is `built` less its first entries.
fn removed(built: &[EncounterId], now: &[EncounterId]) -> Option<usize> {
    let k = built.len().checked_sub(now.len())?;
    (built[k..] == *now).then_some(k)
}

/// Not Java: the determinizer's records of the act's three lists ([`crate::game::DetRecords`];
/// the observation's next-fight tables read them too), rebuilt from the lists the act's
/// constructor rolled (`built`: the same seed's, so the game's own) and the state's, which are
/// those less the heads consumed. An entry leaves `monsterList` when a hallway room is left
/// (it was handed out: the fight) or a boss room is (never handed out), `eliteMonsterList` when
/// an elite room is left, `bossList` when a boss room is entered; the room standing is the one
/// whose head is still in its list. So the counts follow from the lengths and the room's class,
/// and the last entries handed out are the built list's. Returns the records that could not be
/// rebuilt (a list that is not the built one's tail: a mid-act refill, unreachable in a played
/// act), left as a new act's. `rejected` (the relic keys a draw dropped unseen) is not in the
/// state: it starts empty.
fn rebuild_det(g: &mut Game, built: &[Vec<EncounterId>; 3]) -> Vec<&'static str> {
    let mut approximate = Vec::new();
    let boss_gone = removed(&built[2], &g.boss_list).filter(|&k| k <= 2);
    match boss_gone {
        Some(k) => {
            for &b in &built[2][..k] {
                g.det.boss.note_removed(b);
            }
        }
        None => approximate.push("det.boss"),
    }
    // The boss rooms left in this act: each popped a `monsterList` head it never fought.
    let boss_rooms_left = boss_gone
        .unwrap_or(0)
        .saturating_sub((g.room.class == RoomClass::MonsterRoomBoss) as usize);
    let record = |built: &[EncounterId],
                  now: &[EncounterId],
                  head_live: bool,
                  unseen: usize,
                  rec: &mut crate::game::ListRecord| {
        let Some(taken) = removed(built, now)
            .filter(|_| !(head_live && now.is_empty()))
            .and_then(|k| (k + head_live as usize).checked_sub(unseen))
        else {
            return false;
        };
        rec.taken = taken as u32;
        rec.unseen = unseen as u32;
        rec.head_live = head_live;
        rec.recent = [
            taken.checked_sub(2).map(|i| built[i]),
            taken.checked_sub(1).map(|i| built[i]),
        ];
        true
    };
    let class = g.room.class;
    if !record(
        &built[0],
        &g.monster_list,
        class == RoomClass::MonsterRoom,
        boss_rooms_left,
        &mut g.det.monster,
    ) {
        approximate.push("det.monster");
    }
    if !record(
        &built[1],
        &g.elite_monster_list,
        class == RoomClass::MonsterRoomElite,
        0,
        &mut g.det.elite,
    ) {
        approximate.push("det.elite");
    }
    approximate
}

/// The card table (canonical_state.md §5): the master deck is ordinals `0..n` (the traversal
/// starts there and each of its cards is an object of its own), every later ordinal an arena
/// object. A card's `uid` is its ordinal, its `uuid` its uuid class.
fn load_cards(g: &mut Game, state: &Value) -> Res<Vec<CardSlot>> {
    let recs = array(state, "cards")?;
    let master = array(key(state, "player")?, "master_deck").map_err(|e| e.at("player"))?;
    for (i, o) in master.iter().enumerate() {
        if o.as_i64() != Some(i as i64) {
            return Err(
                LoadError::bad("the master deck is not ordinals 0..n in order")
                    .at("player.master_deck"),
            );
        }
    }
    if master.len() > recs.len() {
        return Err(LoadError::bad("a master-deck ordinal outside the card table").at("cards"));
    }
    g.cards.clear();
    g.damage_arrays = DamageArrays::new();
    g.player.master_deck.clear();
    let mut next_uuid = 0;
    let mut cards = Vec::with_capacity(recs.len());
    for (o, r) in recs.iter().enumerate() {
        let mut c = card_record(g, r).map_err(|e| e.at(&format!("cards[{o}]")))?;
        c.uid = o as u32;
        next_uuid = next_uuid.max(c.uuid + 1);
        cards.push(Some(c));
    }
    let n = master.len();
    let mut slots = Vec::with_capacity(recs.len());
    for (o, c) in cards.iter_mut().enumerate().take(n) {
        g.player.master_deck.push(c.take().expect("each card once"));
        slots.push(CardSlot::Master {
            index: o,
            uid: o as u32,
        });
    }
    // The arena's handles are given in an order the records alone decide (a record's bytes
    // without its uuid class, which is numbered along the traversal), never the traversal's:
    // that one follows the draw pile, whose order is hidden, and the determinizer sorts the
    // unknown cards by handle before it shuffles them.
    let keys: Vec<String> = recs[n..]
        .iter()
        .map(|r| {
            let mut r = r.clone();
            if let Value::Obj(m) = &mut r {
                m.insert("uuid".to_string(), Value::Int(0));
            }
            r.to_canonical()
        })
        .collect();
    let mut order: Vec<usize> = (n..recs.len()).collect();
    order.sort_by(|&a, &b| keys[a - n].cmp(&keys[b - n]).then(a.cmp(&b)));
    slots.resize(recs.len(), CardSlot::Master { index: 0, uid: 0 });
    for o in order {
        let c = cards[o].take().expect("each card once");
        slots[o] = CardSlot::Arena(g.cards.push(c));
    }
    g.ids.next_uid = recs.len() as u32;
    g.ids.next_uuid = next_uuid;
    Ok(slots)
}

/// A card record (canonical_state.md §5.3). The display-only upgrade markers are not in it.
fn card_record(g: &mut Game, r: &Value) -> Res<Card> {
    let multi_damage = match key(r, "multi_damage")? {
        Value::Null => None,
        v => {
            let xs = as_arr(v)?
                .iter()
                .map(as_i32)
                .collect::<Res<Vec<i32>>>()
                .map_err(|e| e.at("multi_damage"))?;
            Some(g.damage_arrays.from_slice(&xs))
        }
    };
    let uuid = int(r, "uuid")?;
    if r.get("f").is_none() {
        return Err(LoadError::bad("missing key").at("f"));
    }
    Ok(Card {
        id: constant(string(r, "id")?, CardId::from_java_id, "card id")?,
        uid: 0,
        uuid: u32::try_from(uuid).map_err(|_| LoadError::bad("a negative uuid class"))?,
        upgraded: boolean(r, "upgraded")?,
        times_upgraded: int(r, "times_upgraded")?,
        misc: int(r, "misc")?,
        cost: int(r, "cost")?,
        cost_for_turn: int(r, "cost_for_turn")?,
        is_cost_modified: boolean(r, "is_cost_modified")?,
        is_cost_modified_for_turn: boolean(r, "is_cost_modified_for_turn")?,
        free_to_play_once: boolean(r, "free_to_play_once")?,
        energy_on_use: int(r, "energy_on_use")?,
        ignore_energy_on_use: boolean(r, "ignore_energy_on_use")?,
        base_damage: int(r, "base_damage")?,
        damage: int(r, "damage")?,
        is_damage_modified: boolean(r, "is_damage_modified")?,
        base_block: int(r, "base_block")?,
        block: int(r, "block")?,
        is_block_modified: boolean(r, "is_block_modified")?,
        base_magic: int(r, "base_magic")?,
        magic: int(r, "magic")?,
        is_magic_modified: boolean(r, "is_magic_modified")?,
        base_heal: int(r, "base_heal")?,
        heal: int(r, "heal")?,
        base_draw: int(r, "base_draw")?,
        draw: int(r, "draw")?,
        base_discard: int(r, "base_discard")?,
        discard: int(r, "discard")?,
        multi_damage,
        is_multi_damage: boolean(r, "is_multi_damage")?,
        damage_type: constant(
            string(r, "damage_type")?,
            DamageType::from_java_name,
            "DamageType",
        )?,
        damage_type_for_turn: constant(
            string(r, "damage_type_for_turn")?,
            DamageType::from_java_name,
            "DamageType",
        )?,
        target: constant(
            string(r, "target")?,
            CardTarget::from_java_name,
            "CardTarget",
        )?,
        exhaust: boolean(r, "exhaust")?,
        exhaust_on_use_once: boolean(r, "exhaust_on_use_once")?,
        exhaust_on_fire: boolean(r, "exhaust_on_fire")?,
        is_ethereal: boolean(r, "is_ethereal")?,
        retain: boolean(r, "retain")?,
        self_retain: boolean(r, "self_retain")?,
        is_innate: boolean(r, "is_innate")?,
        purge_on_use: boolean(r, "purge_on_use")?,
        dont_trigger_on_use: boolean(r, "dont_trigger_on_use")?,
        is_in_autoplay: boolean(r, "is_in_autoplay")?,
        return_to_hand: boolean(r, "return_to_hand")?,
        shuffle_back: boolean(r, "shuffle_back")?,
        in_bottle_flame: boolean(r, "in_bottle_flame")?,
        in_bottle_lightning: boolean(r, "in_bottle_lightning")?,
        in_bottle_tornado: boolean(r, "in_bottle_tornado")?,
        upgraded_cost: false,
        upgraded_damage: false,
        upgraded_block: false,
        upgraded_magic: false,
    })
}

/// A list of power records (canonical_state.md §9.2) as power objects of `owner`.
fn load_powers(g: &mut Game, v: &Value, owner: Creature, cx: &LoadCx<'_>) -> Res<Vec<PowerRef>> {
    let mut out = Vec::with_capacity(8);
    for (i, r) in as_arr(v)?.iter().enumerate() {
        let p = load_power(r, owner, cx).map_err(|e| e.at(&format!("[{i}]")))?;
        out.push(g.powers.alloc(p));
    }
    Ok(out)
}

/// One power record (canonical_state.md §9.2) as `owner`'s power object, not in the arena yet.
fn load_power(r: &Value, owner: Creature, cx: &LoadCx<'_>) -> Res<Power> {
    let id = constant(string(r, "id")?, PowerId::from_java_id, "power id")?;
    let mut p = Power::base(id, owner);
    p.amount = int(r, "amount")?;
    p.priority = int(r, "priority")?;
    p.ty = constant(string(r, "type")?, PowerType::from_java_name, "PowerType")?;
    p.is_turn_based = boolean(r, "is_turn_based")?;
    p.is_post_action_power = boolean(r, "is_post_action_power")?;
    p.can_go_negative = boolean(r, "can_go_negative")?;
    p.data = powers::load_f(id, key(r, "f")?, cx).map_err(|e| e.at("f"))?;
    Ok(p)
}

/// The room's monsters (canonical_state.md §9.1), dead and escaped ones included, at their list
/// positions. A value the dump masks (a dead monster's intent, an escaped one's `draw_x`) keeps
/// what a new monster object has: the dump masks it again.
fn load_monsters(
    g: &mut Game,
    state: &Value,
    slots: &[CardSlot],
    twins: &std::cell::RefCell<Twins>,
    fight: Option<&Value>,
) -> Res<Vec<MonRef>> {
    let recs = array(state, "monsters")?;
    g.powers.clear();
    g.mons.begin_group(recs.len());
    // Not Java: the hints' per-monster records (`hints`), one per monster of the list.
    let hinted = match fight {
        Some(h) => {
            let h = as_arr(h).map_err(|e| e.at("(hints).monsters"))?;
            if h.len() != recs.len() {
                return Err(LoadError::bad("not one record per monster").at("(hints).monsters"));
            }
            Some(h)
        }
        None => None,
    };
    // Handles in creation order: the list's, or the hints' ranks (a spawned monster can sit
    // ahead of older ones in the list; the env reads the rank).
    let mut by_age: Vec<usize> = (0..recs.len()).collect();
    if let Some(h) = hinted {
        let ranks = h
            .iter()
            .map(|m| int(m, "rank"))
            .collect::<Res<Vec<i32>>>()
            .map_err(|e| e.at("(hints).monsters"))?;
        by_age.sort_by_key(|&k| ranks[k]);
    }
    let mut refs = vec![MonRef(0); recs.len()];
    for k in by_age {
        refs[k] = g.mons.alloc_ref();
    }
    let cx = LoadCx {
        cards: slots,
        mons: &refs,
        relics: &[],
        twins,
    };
    for (k, r) in recs.iter().enumerate() {
        let at = |e: LoadError| e.at(&format!("[{k}]"));
        let id = constant(
            string(r, "id").map_err(at)?,
            MonsterId::from_java_id,
            "monster id",
        )
        .map_err(at)?;
        let ai = monsters::load_f(id, key(r, "f").map_err(at)?, &cx).map_err(|e| at(e.at("f")))?;
        let max_hp = int(r, "max_hp").map_err(at)?;
        let masked = |k: &str| key(r, k).map(Value::is_null);
        let one = |g: &mut Game| -> Res<()> {
            let m = g.mons.push_new(refs[k], id, max_hp, 0.0, ai);
            m.ty = constant(string(r, "type")?, EnemyType::from_java_name, "EnemyType")?;
            m.c.hp = int(r, "hp")?;
            m.c.block = int(r, "block")?;
            m.c.is_dying = boolean(r, "is_dying")?;
            m.c.is_dead = boolean(r, "is_dead")?;
            m.c.half_dead = boolean(r, "half_dead")?;
            m.c.is_escaping = boolean(r, "is_escaping")?;
            m.escaped = boolean(r, "escaped")?;
            m.escape_next = boolean(r, "escape_next")?;
            m.cannot_escape = boolean(r, "cannot_escape")?;
            m.c.last_damage_taken = int(r, "last_damage_taken")?;
            m.next_move = byte(key(r, "next_move")?).map_err(|e| e.at("next_move"))?;
            m.move_ = match key(r, "move")? {
                Value::Null => None,
                mv => Some(EnemyMoveInfo {
                    next_move: byte(key(mv, "next_move")?).map_err(|e| e.at("move.next_move"))?,
                    intent: constant(string(mv, "intent")?, Intent::from_java_name, "Intent")
                        .map_err(|e| e.at("move"))?,
                    base_damage: int(mv, "base_damage").map_err(|e| e.at("move"))?,
                    multiplier: int(mv, "multiplier").map_err(|e| e.at("move"))?,
                    is_multi_damage: boolean(mv, "is_multi_damage").map_err(|e| e.at("move"))?,
                }),
            };
            for b in array(r, "move_history")? {
                m.move_history
                    .push(byte(b).map_err(|e| e.at("move_history"))?);
            }
            if !masked("intent")? {
                m.intent = constant(string(r, "intent")?, Intent::from_java_name, "Intent")?;
                m.intent_dmg = int(r, "intent_dmg")?;
                m.intent_base_dmg = int(r, "intent_base_dmg")?;
                m.intent_multi_amt = int(r, "intent_multi_amt")?;
                m.is_multi_dmg = boolean(r, "is_multi_dmg")?;
            }
            for d in array(r, "damage")? {
                let info = damage_info(d, &cx).map_err(|e| e.at("damage"))?;
                m.damage.push(info);
            }
            if !masked("draw_x")? {
                m.c.draw_x = float(r, "draw_x")?;
            }
            Ok(())
        };
        one(g).map_err(at)?;
    }
    for (k, r) in recs.iter().enumerate() {
        let at = |e: LoadError| e.at(&format!("[{k}].powers"));
        let ps = load_powers(
            g,
            key(r, "powers").map_err(at)?,
            Creature::Monster(refs[k]),
            &cx,
        )
        .map_err(at)?;
        g.mons.get_mut(refs[k]).c.powers.extend(ps);
    }
    // Not Java: what the player has seen each monster do (`MonsterKnow`): the replica's while it
    // stands in this fight at this turn, else rebuilt from the moves the monster set (the last
    // one is the intent on screen, not made yet).
    let dome = array(key(state, "player")?, "relics")?
        .iter()
        .any(|r| r.get("id").and_then(Value::as_str) == Some(RelicId::RunicDome.java_id()));
    let turn = int(key(state, "am")?, "turn")?;
    for (k, m) in g.mons.list.iter_mut().enumerate() {
        if let Some(h) = hinted {
            let at = |e: LoadError| e.at("(hints).monsters");
            let h = &h[k];
            m.know.turns_taken = u32::try_from(int(h, "turns_taken").map_err(at)?)
                .map_err(|_| at(LoadError::bad("a negative count")))?;
            m.know.suicide_hp = int(h, "suicide_hp").map_err(at)?;
            let moves = array(h, "last_moves").map_err(at)?;
            let hits = array(h, "hits").map_err(at)?;
            if moves.len() != m.know.last_moves.len() || hits.len() != m.know.hits.len() {
                return Err(at(LoadError::bad("last_moves or hits of another length")));
            }
            for (slot, v) in m.know.last_moves.iter_mut().zip(moves) {
                *slot = byte(v).map_err(at)?;
            }
            for (slot, v) in m.know.hits.iter_mut().zip(hits) {
                *slot = u16::try_from(as_i32(v).map_err(at)?)
                    .map_err(|_| at(LoadError::bad("a hit count out of range")))?;
            }
            // (Hints made before the key existed say nothing: unseen.)
            m.know.rolled_seen = h.get("rolled_seen").and_then(Value::as_bool) == Some(true);
            continue;
        }
        // `move_history` also holds the moves set and replaced before they were made (a
        // Writhing Mass hit, a mode shift): shown as intents, unless Runic Dome hides them.
        let h = &m.move_history;
        let set = h.len().saturating_sub(1);
        let made = set.min(usize::try_from(turn - 1).unwrap_or(0));
        m.know.turns_taken = made as u32;
        for (i, slot) in m.know.last_moves.iter_mut().enumerate() {
            *slot = match set.checked_sub(i + 1) {
                Some(j) if !dome && i < made => h[j],
                _ => -1,
            };
        }
        // A rolled base damage (`MonsterKnow::rolled_seen`): unseen here. Whether an earlier
        // intent or hit told the base (which a game played here asks at the time: the
        // player's Intangible then would have shown 1 for every base) the reader cannot know
        // from the history, so it claims nothing of the past; once the whole state is read,
        // [`rolled_seen_from_screen`] sets it where the screen as it stands tells the base.
        // The replica then shows the midpoint a little longer than the player needs, never a
        // number the screen did not tell. (A state the env wrote carries the fact in its
        // hints.)
        m.know.rolled_seen = false;
    }
    Ok(refs)
}

/// A Java `byte` (a monster's move).
fn byte(v: &Value) -> Res<i8> {
    as_i32(v)
        .and_then(|i| i8::try_from(i).map_err(|_| LoadError::bad(format!("{i} is no Java byte"))))
}

/// A damage info record (canonical_state.md §9.1).
fn damage_info(v: &Value, cx: &LoadCx<'_>) -> Res<DamageInfo> {
    let mut d = DamageInfo::new(
        cx.creature(key(v, "owner")?).map_err(|e| e.at("owner"))?,
        int(v, "base")?,
        constant(string(v, "type")?, DamageType::from_java_name, "DamageType")?,
    );
    d.output = int(v, "output")?;
    d.is_modified = boolean(v, "is_modified")?;
    Ok(d)
}

/// `player` (canonical_state.md §8). `chosenClass` is the run's.
fn load_player(
    g: &mut Game,
    state: &Value,
    slots: &[CardSlot],
    mons: &[MonRef],
    twins: &std::cell::RefCell<Twins>,
) -> Res<()> {
    let p = key(state, "player")?;
    let cx = LoadCx {
        cards: slots,
        mons,
        relics: &[],
        twins,
    };
    let smoked = boolean(key(state, "room")?, "smoked")?;
    let pl = &mut g.player;
    pl.c.hp = int(p, "hp")?;
    pl.c.max_hp = int(p, "max_hp")?;
    pl.c.block = int(p, "block")?;
    pl.c.gold = int(p, "gold")?;
    pl.energy = int(p, "energy")?;
    pl.energy_recharge = int(p, "energy_recharge")?;
    pl.energy_master = int(p, "energy_master")?;
    pl.master_hand_size = int(p, "master_hand_size")?;
    pl.game_hand_size = int(p, "game_hand_size")?;
    pl.potion_slots = int(p, "potion_slots")?;
    pl.c.is_dead = boolean(p, "is_dead")?;
    pl.c.is_escaping = boolean(p, "pending_escape")?;
    pl.end_turn_queued = boolean(p, "end_turn_queued")?;
    pl.is_ending_turn = boolean(p, "is_ending_turn")?;
    pl.c.is_bloodied = boolean(p, "is_bloodied")?;
    pl.c.last_damage_taken = int(p, "last_damage_taken")?;
    pl.damaged_this_combat = int(p, "damaged_this_combat")?;
    pl.cards_played_this_turn = int(p, "cards_played_this_turn")?;
    // Masked while the room is smoked (the escape's drift is not modelled): the start's value.
    if !smoked {
        pl.c.draw_x = float(p, "draw_x")?;
    }
    pl.c.flip_horizontal = boolean(p, "flip_horizontal")?;
    pl.potions.clear();
    for (i, s) in array(p, "potions")?.iter().enumerate() {
        pl.potions.push(match s {
            Value::Null => None,
            s => Some(potions::new(
                potion_id(key(s, "id")?).map_err(|e| e.at(&format!("potions[{i}]")))?,
            )),
        });
    }
    if pl.potions.len() != usize::try_from(pl.potion_slots).unwrap_or(usize::MAX) {
        return Err(LoadError::bad("not one entry per potion slot").at("potions"));
    }
    pl.hand = cx.cards(key(p, "hand")?).map_err(|e| e.at("hand"))?;
    pl.draw = cx.cards(key(p, "draw")?).map_err(|e| e.at("draw"))?;
    pl.discard = cx.cards(key(p, "discard")?).map_err(|e| e.at("discard"))?;
    pl.exhaust = cx.cards(key(p, "exhaust")?).map_err(|e| e.at("exhaust"))?;
    pl.limbo = cx.cards(key(p, "limbo")?).map_err(|e| e.at("limbo"))?;
    pl.card_in_use = cx
        .card_opt(key(p, "card_in_use")?)
        .map_err(|e| e.at("card_in_use"))?;
    // The sparse keys: absent means the default (canonical_state.md §8).
    pl.orbs = match p.get("orbs") {
        Some(v) => orbs(v).map_err(|e| e.at("orbs"))?,
        None => OrbSlots::new(),
    };
    pl.max_orbs = p.get("max_orbs").map_or(Ok(0), as_i32)?;
    pl.master_max_orbs = p.get("master_max_orbs").map_or(Ok(0), as_i32)?;
    pl.stance = match p.get("stance") {
        Some(v) => crate::characters::abstract_player::PlayerStance::of(
            stance(v).map_err(|e| e.at("stance"))?,
        ),
        None => crate::characters::abstract_player::PlayerStance::NEUTRAL,
    };
    let mut held = Vec::new();
    for (i, r) in array(p, "relics")?.iter().enumerate() {
        let mut relic = cx.relic(r).map_err(|e| e.at(&format!("relics[{i}]")))?;
        relic.is_obtained = true;
        held.push(relic);
    }
    g.player.relics = held;
    let powers =
        load_powers(g, key(p, "powers")?, Creature::Player, &cx).map_err(|e| e.at("powers"))?;
    g.player.c.powers.clear();
    g.player.c.powers.extend(powers);
    Ok(())
}

fn encounters(v: &Value, k: &str) -> Res<Vec<EncounterId>> {
    array(v, k)?
        .iter()
        .map(|e| constant(as_str(e)?, EncounterId::from_java_id, "encounter key"))
        .collect::<Res<_>>()
        .map_err(|e| e.at(k))
}

fn event_ids(v: &Value, k: &str) -> Res<Vec<EventId>> {
    array(v, k)?
        .iter()
        .map(|e| constant(as_str(e)?, EventId::from_java_id, "event id"))
        .collect::<Res<_>>()
        .map_err(|e| e.at(k))
}

fn relic_ids(v: &Value, k: &str) -> Res<Vec<RelicId>> {
    array(v, k)?
        .iter()
        .map(relic_id)
        .collect::<Res<_>>()
        .map_err(|e| e.at(k))
}

fn pair(v: &Value) -> Res<(i32, i32)> {
    match as_arr(v)? {
        [x, y] => Ok((as_i32(x)?, as_i32(y)?)),
        _ => Err(LoadError::bad("not an [x, y] pair")),
    }
}

/// `run` (canonical_state.md §6): the act is the built one; the floor, the map position and
/// path, the lists and pools, the pity counters, the keys.
fn load_run(g: &mut Game, r: &Value) -> Res<()> {
    g.floor_num = int(r, "floor")?;
    g.first_room_chosen = boolean(r, "first_room_chosen")?;
    g.curr_map_node = pair(key(r, "curr_map_node")?).map_err(|e| e.at("curr_map_node"))?;
    g.path_x.clear();
    g.path_y.clear();
    for p in array(r, "path")? {
        let (x, y) = pair(p).map_err(|e| e.at("path"))?;
        g.path_x.push(x);
        g.path_y.push(y);
    }
    g.monster_list = encounters(r, "monster_list")?;
    g.elite_monster_list = encounters(r, "elite_monster_list")?;
    g.boss_list = encounters(r, "boss_list")?;
    g.boss_key = match key(r, "boss_key")? {
        Value::Null => None,
        v => Some(
            constant(as_str(v)?, EncounterId::from_java_id, "encounter key")
                .map_err(|e| e.at("boss_key"))?,
        ),
    };
    g.event_list = event_ids(r, "event_list")?;
    g.shrine_list = event_ids(r, "shrine_list")?;
    g.special_one_time_event_list = event_ids(r, "special_one_time_event_list")?;
    let pools = key(r, "relic_pools")?;
    g.relic_pools.common = relic_ids(pools, "common").map_err(|e| e.at("relic_pools"))?;
    g.relic_pools.uncommon = relic_ids(pools, "uncommon").map_err(|e| e.at("relic_pools"))?;
    g.relic_pools.rare = relic_ids(pools, "rare").map_err(|e| e.at("relic_pools"))?;
    g.relic_pools.shop = relic_ids(pools, "shop").map_err(|e| e.at("relic_pools"))?;
    g.relic_pools.boss = relic_ids(pools, "boss").map_err(|e| e.at("relic_pools"))?;
    g.relics_to_remove_on_start = relic_ids(r, "relics_to_remove_on_start")?;
    g.rng.card_blizz_randomizer = int(r, "card_blizz_randomizer")?;
    g.rng.blizzard_potion_mod = int(r, "blizzard_potion_mod")?;
    g.purge_cost = int(r, "purge_cost")?;
    let ch = key(r, "event_chances")?;
    g.event_chances.elite = float(ch, "elite").map_err(|e| e.at("event_chances"))?;
    g.event_chances.monster = float(ch, "monster").map_err(|e| e.at("event_chances"))?;
    g.event_chances.shop = float(ch, "shop").map_err(|e| e.at("event_chances"))?;
    g.event_chances.treasure = float(ch, "treasure").map_err(|e| e.at("event_chances"))?;
    if let Some(fa) = r.get("final_act") {
        g.final_act.emerald = boolean(fa, "has_emerald_key").map_err(|e| e.at("final_act"))?;
        g.final_act.ruby = boolean(fa, "has_ruby_key").map_err(|e| e.at("final_act"))?;
        g.final_act.sapphire = boolean(fa, "has_sapphire_key").map_err(|e| e.at("final_act"))?;
        // The burning elite: the built map marked its own (the run just built holds no key);
        // the state's marks replace it.
        let marked: Vec<(i32, i32)> = g
            .map
            .rows()
            .iter()
            .flatten()
            .filter(|n| n.has_emerald_key)
            .map(|n| (n.x, n.y))
            .collect();
        for (x, y) in marked {
            g.map.node_mut(x, y).has_emerald_key = false;
        }
        for n in array(fa, "emerald_nodes").map_err(|e| e.at("final_act"))? {
            let (x, y) = pair(n).map_err(|e| e.at("final_act.emerald_nodes"))?;
            if g.map.get(x, y).is_none() {
                return Err(
                    LoadError::bad(format!("no map node ({x}, {y})")).at("final_act.emerald_nodes")
                );
            }
            g.map.node_mut(x, y).has_emerald_key = true;
        }
    }
    // The nodes walked in this act are marked as the map screen marks them (`taken`: display in
    // Java, the env's map view here): the path's entries since the act's first row.
    let start = g.path_y.iter().rposition(|&y| y == 0).unwrap_or(0);
    for i in start..g.path_x.len() {
        let (x, y) = (g.path_x[i], g.path_y[i]);
        if g.map.get(x, y).is_none() {
            continue;
        }
        g.map.node_mut(x, y).taken = true;
        if let (Some(&nx), Some(&ny)) = (g.path_x.get(i + 1), g.path_y.get(i + 1))
            && let Some(e) = g.map.node_mut(x, y).edge_connected_to(nx, ny)
        {
            e.mark_as_taken();
        }
    }
    Ok(())
}

/// `rng` (canonical_state.md §7): the 13 streams and `neowRng`, each `[s0, s1, counter]`.
fn load_rng(g: &mut Game, r: &Value) -> Res<()> {
    let stream = |v: &Value| -> Res<StsRandom> {
        match as_arr(v)? {
            [s0, s1, c] => Ok(StsRandom::from_state(
                s0.as_i64().ok_or_else(|| LoadError::bad("s0 is no long"))?,
                s1.as_i64().ok_or_else(|| LoadError::bad("s1 is no long"))?,
                as_i32(c)?,
            )),
            _ => Err(LoadError::bad("a stream is [s0, s1, counter]")),
        }
    };
    for s in Stream::ALL {
        *g.rng.get_mut(s) = stream(key(r, s.java_name())?).map_err(|e| e.at(s.java_name()))?;
    }
    g.rng.neow = match key(r, "neowRng")? {
        Value::Null => None,
        v => Some(stream(v).map_err(|e| e.at("neowRng"))?),
    };
    Ok(())
}

fn room_class(s: &str) -> Res<RoomClass> {
    // `rooms.EmptyRoom` is both the engine's pre-episode room and Java's EmptyRoom: in a run it
    // is the room a later act starts in (`currMapNode.room` until the first map click).
    [
        RoomClass::MonsterRoom,
        RoomClass::MonsterRoomElite,
        RoomClass::MonsterRoomBoss,
        RoomClass::EventRoom,
        RoomClass::NeowRoom,
        RoomClass::TreasureRoom,
        RoomClass::TreasureRoomBoss,
        RoomClass::RestRoom,
        RoomClass::ShopRoom,
        RoomClass::EmptyRoom,
        RoomClass::VictoryRoom,
        RoomClass::TrueVictoryRoom,
    ]
    .into_iter()
    .find(|c| c.java_class() == s)
    .ok_or_else(|| LoadError::unsupported(format!("room class {s:?}")))
}

/// A list of reward item records (canonical_state.md §6), the room's: a relic or potion item
/// holds a new object of its id (the record has nothing more of it).
fn reward_items(v: &Value, card: &dyn Fn(&Value) -> Res<CardRef>) -> Res<Vec<RewardItem>> {
    let items = as_arr(v)?;
    // The room's capacity (`Room::none`): a thief's death adds an item on the decision path.
    let mut out = Vec::with_capacity(items.len().max(8));
    for (i, it) in items.iter().enumerate() {
        let one = || -> Res<RewardItem> {
            let ty = match string(it, "type")? {
                "CARD" => RewardType::Card,
                "GOLD" => RewardType::Gold,
                "RELIC" => RewardType::Relic,
                "POTION" => RewardType::Potion,
                "STOLEN_GOLD" => RewardType::StolenGold,
                "EMERALD_KEY" => RewardType::EmeraldKey,
                "SAPPHIRE_KEY" => RewardType::SapphireKey,
                other => return Err(LoadError::bad(format!("no RewardType {other:?}"))),
            };
            Ok(RewardItem {
                ty,
                gold_amt: int(it, "gold")?,
                bonus_gold: int(it, "bonus_gold")?,
                relic: match key(it, "relic")? {
                    Value::Null => None,
                    r => Some(Relic::make_copy(relic_id(r).map_err(|e| e.at("relic"))?)),
                },
                potion: match key(it, "potion")? {
                    Value::Null => None,
                    p => Some(potions::new(potion_id(p).map_err(|e| e.at("potion"))?)),
                },
                cards: match key(it, "cards")? {
                    Value::Null => Vec::new(),
                    c => as_arr(c)
                        .and_then(|l| l.iter().map(card).collect::<Res<Vec<CardRef>>>())
                        .map_err(|e| e.at("cards"))?,
                },
                is_done: boolean(it, "is_done")?,
                ignore_reward: boolean(it, "ignore_reward")?,
                relic_link: match key(it, "relic_link")? {
                    Value::Null => None,
                    l => Some(
                        as_i32(l)
                            .ok()
                            .and_then(|l| u32::try_from(l).ok())
                            .filter(|&l| (l as usize) < items.len())
                            .ok_or_else(|| LoadError::bad("no such item").at("relic_link"))?,
                    ),
                },
                room_slot: None,
                hidden: None,
            })
        };
        out.push(one().map_err(|e| e.at(&format!("[{i}]")))?);
    }
    Ok(out)
}

/// `room` (canonical_state.md §6): a new room of the class, its flags, its rewards and, by
/// class, its event, chest, shop or campfire.
fn load_room(g: &mut Game, r: &Value, cx: &LoadCx<'_>) -> Res<()> {
    let class = room_class(string(r, "class")?).map_err(|e| e.at("class"))?;
    let mut room = Room::new_of(class);
    room.phase = constant(string(r, "phase")?, RoomPhase::from_java_name, "RoomPhase")
        .map_err(|e| e.at("phase"))?;
    room.is_battle_over = boolean(r, "is_battle_over")?;
    room.cannot_lose = boolean(r, "cannot_lose")?;
    room.skip_monster_turn = boolean(r, "skip_monster_turn")?;
    room.smoked = boolean(r, "smoked")?;
    room.mugged = boolean(r, "mugged")?;
    room.combat_start_pending = boolean(r, "combat_start_pending")?;
    room.elite_trigger = boolean(r, "elite_trigger")?;
    room.combat_event = boolean(r, "combat_event")?;
    room.reward_allowed = boolean(r, "reward_allowed")?;
    room.reward_time = boolean(r, "reward_time")?;
    room.rewards =
        reward_items(key(r, "rewards")?, &|v| cx.card(v)).map_err(|e| e.at("rewards"))?;
    if let Some(e) = r.get("event")
        && !e.is_null()
    {
        room.event = Some(Box::new(event(e, cx).map_err(|e| e.at("event"))?));
    }
    if let Some(c) = r.get("chest")
        && !c.is_null()
    {
        room.chest = Some(chest(c).map_err(|e| e.at("chest"))?);
    }
    if let Some(c) = r.get("chose_relic") {
        room.chose_relic = as_bool(c).map_err(|e| e.at("chose_relic"))?;
    }
    if let Some(s) = r.get("shop") {
        room.shop = Some(Shop {
            shop_rarity_bonus: int(s, "rarity_bonus").map_err(|e| e.at("shop"))?,
            merchant: boolean(s, "merchant")
                .map_err(|e| e.at("shop"))?
                .then(crate::shop::merchant::Merchant::default),
            // Not Java (the determinizer's "the stock was shown"): a room being left.
            screen_opened: true,
        });
    }
    if let Some(c) = r.get("campfire")
        && !c.is_null()
    {
        let mut buttons = Vec::new();
        for b in array(c, "buttons").map_err(|e| e.at("campfire"))? {
            let class = string(b, "class").map_err(|e| e.at("campfire.buttons"))?;
            let kind = [
                CampfireOptionKind::Rest,
                CampfireOptionKind::Smith,
                CampfireOptionKind::Lift,
                CampfireOptionKind::Toke,
                CampfireOptionKind::Dig,
                CampfireOptionKind::Recall,
            ]
            .into_iter()
            .find(|k| k.java_class() == class)
            .ok_or_else(|| {
                LoadError::bad(format!("no campfire option {class:?}")).at("campfire.buttons")
            })?;
            buttons.push(CampfireOption {
                kind,
                usable: boolean(b, "usable").map_err(|e| e.at("campfire.buttons"))?,
            });
        }
        room.campfire = Some(CampfireUi {
            hidden: boolean(c, "hidden").map_err(|e| e.at("campfire"))?,
            something_selected: boolean(c, "something_selected").map_err(|e| e.at("campfire"))?,
            // `hideStuffTimer` is not in the state: its one effect is `hidden` (dumped).
            hide_stuff_timer: 0.5f32.to_bits(),
            buttons,
            click: None,
        });
    }
    g.room = room;
    Ok(())
}

/// An event record (canonical_state.md §6). The dialog's buttons are in the state only as their
/// `isDisabled` flags: each is a button without a label, which is what an event that is over
/// needs (the env shows no option of it); at a dialog in scope ([`Scope::Event`]) the class
/// rebuilds the labels afterwards ([`events::relabel`]).
fn event(e: &Value, cx: &LoadCx<'_>) -> Res<EventState> {
    let class = string(e, "class")?;
    let id = EventId::ALL
        .iter()
        .copied()
        .find(|id| id.java_class() == class)
        .ok_or_else(|| LoadError::bad(format!("no event class {class:?}")).at("class"))?;
    let f = key(e, "f")?;
    // `f` is null only for a class the export does not list (canonical_state.md §6).
    let data = match (f.is_null(), events::is_listed(id)) {
        (true, false) => events::EventData::None,
        (true, true) => return Err(LoadError::bad("null for a listed event class").at("f")),
        (false, _) => events::load_f(id, f, cx).map_err(|e| e.at("f"))?,
    };
    let mut ev = EventState::base(id, events::event_type(id), data);
    ev.wait_timer = WaitTimer::Zero;
    ev.has_focus = boolean(e, "has_focus")?;
    ev.has_dialog = boolean(e, "has_dialog")?;
    ev.screen_num = int(e, "screen_num")?;
    ev.combat_time = boolean(e, "combat_time")?;
    ev.no_cards_in_rewards = boolean(e, "no_cards_in_rewards")?;
    let options = array(e, "dialog_options")?;
    ev.dialog.show = !options.is_empty();
    for o in options {
        let disabled = as_bool(o).map_err(|e| e.at("dialog_options"))?;
        ev.dialog.options.push(DialogOption::new(0, &[], disabled));
    }
    Ok(ev)
}

/// A chest record (canonical_state.md §6).
fn chest(c: &Value) -> Res<Chest> {
    let class = string(c, "class")?;
    let kind = [
        ChestKind::Small,
        ChestKind::Medium,
        ChestKind::Large,
        ChestKind::Boss,
    ]
    .into_iter()
    .find(|k| k.java_class() == class)
    .ok_or_else(|| LoadError::bad(format!("no chest class {class:?}")).at("class"))?;
    let relic_reward = match key(c, "relic_reward")? {
        Value::Null => None,
        v => Some(
            [
                RelicReward::CommonRelic,
                RelicReward::UncommonRelic,
                RelicReward::RareRelic,
            ]
            .into_iter()
            .find(|r| Some(r.java_name()) == v.as_str())
            .ok_or_else(|| LoadError::bad("no RelicReward").at("relic_reward"))?,
        ),
    };
    let mut relics = Vec::new();
    if let Some(l) = c.get("relics") {
        for r in as_arr(l).map_err(|e| e.at("relics"))? {
            relics.push(Relic::make_copy(relic_id(r).map_err(|e| e.at("relics"))?));
        }
    }
    Ok(Chest {
        kind,
        is_open: boolean(c, "is_open")?,
        common_chance: int(c, "common_chance")?,
        uncommon_chance: int(c, "uncommon_chance")?,
        rare_chance: int(c, "rare_chance")?,
        gold_chance: int(c, "gold_chance")?,
        gold_amt: int(c, "gold_amt")?,
        relic_reward,
        gold_reward: boolean(c, "gold_reward")?,
        cursed: boolean(c, "cursed")?,
        relics,
        click: false,
    })
}

/// `ui` (canonical_state.md §6): the screen and its flags, new buttons, and the map's block.
/// The other screens' blocks are [`load_screens`]', once the side values are in.
fn load_ui(g: &mut Game, u: &Value) -> Res<()> {
    let screen = constant(
        string(u, "screen")?,
        CurrentScreen::from_java_name,
        "CurrentScreen",
    )
    .map_err(|e| e.at("screen"))?;
    let mut ui = Ui {
        screen,
        ..Ui::default()
    };
    ui.is_screen_up = boolean(u, "is_screen_up")?;
    ui.previous_screen = match key(u, "previous_screen")? {
        Value::Null => None,
        v => Some(
            constant(as_str(v)?, CurrentScreen::from_java_name, "CurrentScreen")
                .map_err(|e| e.at("previous_screen"))?,
        ),
    };
    ui.end_turn_enabled = boolean(u, "end_turn_enabled")?;
    ui.proceed.calling_bell_check = boolean(u, "calling_bell_check")?;
    if screen == CurrentScreen::Map {
        let m = key(u, "map")?;
        g.map.at_boss = boolean(m, "at_boss").map_err(|e| e.at("map"))?;
        ui.map_screen.dismissable = boolean(m, "dismissable").map_err(|e| e.at("map"))?;
        // `DungeonMapScreen.open` (J:screens/DungeonMapScreen.java:303-350): Proceed
        // hidden, the cancel button ("Return") shown unless the act's opening scroll (the
        // side value `ui` says so itself where a writer gives it).
        ui.proceed.hidden = true;
        ui.cancel_button.hidden = !ui.map_screen.dismissable;
    } else {
        // `dungeonMapScreen.map.atBoss` is in the state only with the map's block: set by
        // `getBoss()` alone, which the boss room's entry calls (J:dungeons/AbstractDungeon.java:
        // 2129-2133, rooms/MonsterRoomBoss.java:18), and cleared by the next act's
        // `dungeonTransitionSetup` alone (:2731). So it is set exactly in the boss's room and
        // the rooms that follow it in its act. Not logic off the map, but the env's
        // next-room tables read it (`crate::next_rooms`).
        g.map.at_boss = matches!(
            g.room.class,
            RoomClass::MonsterRoomBoss
                | RoomClass::TreasureRoomBoss
                | RoomClass::VictoryRoom
                | RoomClass::TrueVictoryRoom
        );
    }
    g.ui = ui;
    Ok(())
}

/// The cards the side values' lists name that the state's card table does not hold
/// (`screens.cards`, [`extras`]), as arena cards of the loaded game: those of the lists the
/// reader will read ([`SideCards::load`]), by their index in `screens.cards`.
struct SideCards {
    handles: Vec<Option<CardRef>>,
}

/// `"x<k>"`: card `k` of `screens.cards`.
fn side_ref(v: &Value) -> Option<usize> {
    v.as_str()?.strip_prefix('x')?.parse().ok()
}

/// Whether the reader reads the side values' shop record and reward items for `state`: the
/// shop's in a shop room whose screen is not the current one, the reward screen's while it is
/// not the current one.
fn side_lists_read<'a>(state: &Value, extra: &'a Value) -> Res<[Option<&'a Value>; 2]> {
    let screen = string(key(state, "ui")?, "screen").map_err(|e| e.at("ui"))?;
    let class = string(key(state, "room")?, "class").map_err(|e| e.at("room"))?;
    let sc = side_value(extra, "screens");
    let shop = sc
        .and_then(|s| side_value(s, "shop"))
        .filter(|_| class == RoomClass::ShopRoom.java_class() && screen != "SHOP");
    let rewards = sc
        .and_then(|s| side_value(s, "combat_reward"))
        .and_then(|s| side_value(s, "rewards"))
        .filter(|_| screen != "COMBAT_REWARD");
    Ok([shop, rewards])
}

impl SideCards {
    /// Pushes the cards of `screens.cards` that the lists the reader will read name, after the
    /// state's own cards, in an order their records alone decide (as [`load_cards`]); each a
    /// card object of its own (a new `uid`), in the uuid class its record says.
    fn load(g: &mut Game, state: &Value, extra: &Value) -> Res<SideCards> {
        let [shop, rewards] = side_lists_read(state, extra)?;
        let mut named = std::collections::BTreeSet::new();
        let mut scan = |l: &Value| {
            for k in l.as_array().into_iter().flatten().filter_map(side_ref) {
                named.insert(k);
            }
        };
        if let Some(s) = shop {
            for k in ["colored_cards", "colorless_cards"] {
                scan(s.get(k).unwrap_or(&Value::Null));
            }
        }
        for it in rewards.and_then(Value::as_array).into_iter().flatten() {
            scan(it.get("cards").unwrap_or(&Value::Null));
        }
        let recs = match side_value(extra, "screens").and_then(|s| side_value(s, "cards")) {
            Some(l) => as_arr(l).map_err(|e| e.at("cards"))?,
            None => &[],
        };
        let mut handles = vec![None; recs.len()];
        // The state's uuid classes are numbered from 0 ([`load_cards`]): a record's class is
        // one of them, or the `j`-th new one.
        let classes = g.ids.next_uuid;
        let mut cards = Vec::with_capacity(named.len());
        for &k in &named {
            let at = |e: LoadError| e.at(&format!("cards[{k}]"));
            let r = recs
                .get(k)
                .ok_or_else(|| at(LoadError::bad("no such record")))?;
            let class = int(r, "uuid").map_err(at)?;
            let uuid = if class < 0 {
                (classes as i64 - 1 - class as i64) as u32
            } else if (class as u32) < classes {
                class as u32
            } else {
                return Err(at(LoadError::bad("a uuid class the state does not have")));
            };
            let mut r = r.clone();
            if let Value::Obj(m) = &mut r {
                m.insert("uuid".to_string(), Value::Int(0));
            }
            let mut c = card_record(g, &r).map_err(at)?;
            c.uuid = uuid;
            cards.push((r.to_canonical(), k, c));
        }
        cards.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        for (_, k, mut c) in cards {
            c.uid = g.ids.next_uid;
            g.ids.next_uid += 1;
            g.ids.next_uuid = g.ids.next_uuid.max(c.uuid + 1);
            handles[k] = Some(g.cards.push(c));
        }
        Ok(SideCards { handles })
    }

    /// A card a side list names: `"x<k>"`, or an ordinal of the state's card table.
    fn card(&self, cx: &LoadCx<'_>, v: &Value) -> Res<CardRef> {
        match v {
            Value::Str(_) => side_ref(v)
                .and_then(|k| self.handles.get(k).copied().flatten())
                .ok_or_else(|| LoadError::bad(format!("no side card {v:?}"))),
            _ => cx.card(v),
        }
    }
}

/// The hand select's fields but its selected cards: `ui.hand_select` (canonical_state.md §6), or
/// the side value `screens.hand_select` that the last use left.
fn hand_select_flags(g: &mut Game, v: &Value) -> Res<()> {
    let s = &mut g.ui.hand_select;
    s.any_number = boolean(v, "any_number")?;
    s.can_pick_zero = boolean(v, "can_pick_zero")?;
    s.button_disabled = boolean(v, "confirm_disabled")?;
    s.for_transform = boolean(v, "for_transform")?;
    s.for_upgrade = boolean(v, "for_upgrade")?;
    s.num_cards_to_select = int(v, "num_cards_to_select")?;
    s.up_to = boolean(v, "up_to")?;
    s.were_cards_retrieved = boolean(v, "were_cards_retrieved")?;
    Ok(())
}

/// A shop screen's record (canonical_state.md §6 `ui.shop`; the side value `screens.shop`):
/// the stock and its prices, the purge. A relic or potion slot holds a new object of its id.
fn shop_screen(v: &Value, card: &dyn Fn(&Value) -> Res<CardRef>) -> Res<ShopScreen> {
    let prices = key(v, "prices")?;
    let cards = |k: &str, pk: &str| -> Res<Vec<ShopCard>> {
        let cards = array(v, k)?;
        let prices = array(prices, pk).map_err(|e| e.at("prices"))?;
        if cards.len() != prices.len() {
            return Err(LoadError::bad("not one price per card").at(k));
        }
        cards
            .iter()
            .zip(prices)
            .map(|(c, p)| {
                Ok(ShopCard {
                    card: card(c).map_err(|e| e.at(k))?,
                    price: as_i32(p).map_err(|e| e.at("prices"))?,
                })
            })
            .collect()
    };
    let mut s = ShopScreen::default();
    s.colored_cards.extend(cards("colored_cards", "colored")?);
    s.colorless_cards
        .extend(cards("colorless_cards", "colorless")?);
    for (i, r) in array(v, "relics")?.iter().enumerate() {
        let at = |e: LoadError| e.at(&format!("relics[{i}]"));
        s.relics.push(StoreRelic {
            relic: Relic::make_copy(relic_id(key(r, "id").map_err(at)?).map_err(at)?),
            price: int(r, "price").map_err(at)?,
            is_purchased: boolean(r, "is_purchased").map_err(at)?,
        });
    }
    for (i, p) in array(v, "potions")?.iter().enumerate() {
        let at = |e: LoadError| e.at(&format!("potions[{i}]"));
        s.potions.push(StorePotion {
            potion: potions::new(potion_id(key(p, "id").map_err(at)?).map_err(at)?),
            price: int(p, "price").map_err(at)?,
            is_purchased: boolean(p, "is_purchased").map_err(at)?,
        });
    }
    s.purge_available = boolean(v, "purge_available")?;
    s.actual_purge_cost = int(v, "actual_purge_cost")?;
    Ok(s)
}

/// The reward screen's items (`ui.combat_reward.rewards`, or the side value
/// `screens.combat_reward.rewards`) with `slots`, the side value `room_slots`: each item is the
/// room's item its slot names (Java shares the object: the two must agree, and the key link is
/// the room's) or the screen's alone.
fn screen_rewards(
    g: &Game,
    v: &Value,
    slots: Option<&Value>,
    card: &dyn Fn(&Value) -> Res<CardRef>,
) -> Res<Vec<RewardItem>> {
    let mut items = reward_items(v, card)?;
    if items.is_empty() {
        return Ok(items);
    }
    let Some(slots) = slots else {
        return Err(LoadError::unsupported(
            "reward items on the screen and no side value `screens.combat_reward.room_slots`",
        ));
    };
    let at = |e: LoadError| e.at("(extras).screens.combat_reward.room_slots");
    let slots = as_arr(slots).map_err(at)?;
    if slots.len() != items.len() {
        return Err(at(LoadError::bad("not one entry per item of the screen")));
    }
    let same = crate::canonical::dump::same_item;
    // The records' links are indices of the screen's list; an item's own is its room object's.
    let links: Vec<Option<u32>> = items.iter().map(|it| it.relic_link).collect();
    for (k, s) in slots.iter().enumerate() {
        let slot = match s {
            Value::Null => None,
            s => Some(
                as_i32(s)
                    .ok()
                    .and_then(|s| u32::try_from(s).ok())
                    .filter(|&s| (s as usize) < g.room.rewards.len())
                    .ok_or_else(|| at(LoadError::bad("no such room item")))?,
            ),
        };
        if slot.is_some() && items[..k].iter().any(|it| it.room_slot == slot) {
            return Err(at(LoadError::bad("two items of one room item")));
        }
        let it = &mut items[k];
        it.room_slot = slot;
        it.relic_link = match slot {
            Some(s) => {
                let room = &g.room.rewards[s as usize];
                if !same(it, room) {
                    return Err(at(LoadError::bad(format!(
                        "item {k} is not the room's item {s}"
                    ))));
                }
                room.relic_link
            }
            None => None,
        };
    }
    for (k, it) in items.iter().enumerate() {
        let shown = it
            .relic_link
            .and_then(|l| items.iter().rposition(|o| o.room_slot == Some(l)));
        if shown.map(|i| i as u32) != links[k] {
            return Err(at(LoadError::bad(format!(
                "item {k}'s key link is not its room item's"
            ))));
        }
    }
    Ok(items)
}

/// `ui.grid` outside a fight (canonical_state.md §6): a grid over master-deck cards (the
/// campfire's Smith and Toke, the shop's purge, a relic's or Neow's pick) or over new cards (the
/// confirmation grid of Calling Bell and Pandora's Box), with `side` the side value
/// `screens.grid` (the confirm step's `hovered`). A pile's or a combat group's grid is a
/// fight's.
fn load_grid(g: &mut Game, r: &Value, side: Option<&Value>, cx: &LoadCx<'_>) -> Res<()> {
    let slots = |k: &str| -> Res<Vec<CardSlot>> {
        match key(r, k)? {
            Value::Arr(l) => l
                .iter()
                .map(|v| cx.slot(v))
                .collect::<Res<_>>()
                .map_err(|e| e.at(k)),
            _ => Err(LoadError::unsupported("a grid over a pile, or none, outside a fight").at(k)),
        }
    };
    let master = |l: &[CardSlot]| -> Option<Vec<usize>> {
        l.iter()
            .map(|s| match s {
                CardSlot::Master { index, .. } => Some(*index),
                CardSlot::Arena(_) => None,
            })
            .collect()
    };
    let arena = |l: &[CardSlot]| -> Option<Vec<CardRef>> {
        l.iter()
            .map(|s| match s {
                CardSlot::Arena(c) => Some(*c),
                CardSlot::Master { .. } => None,
            })
            .collect()
    };
    let (target, selected) = (slots("target")?, slots("selected")?);
    let confirming = boolean(r, "is_just_for_confirming")?;
    let s = &mut g.ui.grid;
    s.target = None;
    s.group_target = false;
    // A master-deck group's cards are the deck's own objects; the confirmation grid's are new
    // ones (an empty group is told by the grid's kind).
    match (master(&target), arena(&target)) {
        (Some(d), _) if !(confirming && d.is_empty()) => {
            s.deck_selected = master(&selected).ok_or_else(|| {
                LoadError::bad("a card outside the master deck selected in a deck grid")
                    .at("selected")
            })?;
            s.deck_target = Some(d);
        }
        (_, Some(a)) => {
            s.selected = arena(&selected).ok_or_else(|| {
                LoadError::bad("a master-deck card selected among new cards").at("selected")
            })?;
            s.arena_target = Some(a);
        }
        _ => {
            return Err(
                LoadError::unsupported("a grid of master-deck and other cards").at("target"),
            );
        }
    }
    s.any_number = boolean(r, "any_number")?;
    s.can_cancel = boolean(r, "can_cancel")?;
    s.card_select_amount = int(r, "card_select_amount")?;
    s.confirm_disabled = boolean(r, "confirm_disabled")?;
    s.confirm_hidden = boolean(r, "confirm_hidden")?;
    s.confirm_screen_up = boolean(r, "confirm_screen_up")?;
    s.for_clarity = boolean(r, "for_clarity")?;
    s.for_purge = boolean(r, "for_purge")?;
    s.for_transform = boolean(r, "for_transform")?;
    s.for_upgrade = boolean(r, "for_upgrade")?;
    s.is_just_for_confirming = confirming;
    s.num_cards = int(r, "num_cards")?;
    s.ritual_anim_timer = float(r, "ritual_anim_timer")?.to_bits();
    // The confirm step's card (`hoveredCard`) is not in the state.
    s.hovered_deck = None;
    if s.confirm_screen_up {
        let at = |e: LoadError| e.at("(extras).screens.grid.hovered");
        let h = side.and_then(|v| side_value(v, "hovered")).ok_or_else(|| {
            LoadError::unsupported("a grid's confirm step and no side value `screens.grid.hovered`")
        })?;
        s.hovered_deck = Some(match cx.slot(h).map_err(at)? {
            CardSlot::Master { index, .. }
                if s.deck_target.as_ref().is_some_and(|d| d.contains(&index)) =>
            {
                index
            }
            _ => return Err(at(LoadError::bad("not a card of the grid's group"))),
        });
    }
    Ok(())
}

/// The static screens' contents (canonical_state.md §6 "The screen blocks"): the current
/// screen's block from the state, over the side values' scalars ([`load_extras`]); the lists a
/// room's decision reads behind the current screen from the side values (`screens.shop`,
/// `screens.combat_reward.rewards`); and what no state holds of a shop (`shop_seen`).
#[allow(clippy::too_many_arguments)]
fn load_screens(
    g: &mut Game,
    state: &Value,
    extra: &Value,
    hints: &Value,
    scope: Scope,
    cx: &LoadCx<'_>,
    side: &SideCards,
    approximate: &mut Vec<&'static str>,
) -> Res<()> {
    let u = key(state, "ui")?;
    let screen = g.ui.screen;
    let state_card = |v: &Value| cx.card(v);
    let side_card = |v: &Value| side.card(cx, v);
    let slots = side_value(extra, "screens")
        .and_then(|s| side_value(s, "combat_reward"))
        .and_then(|s| side_value(s, "room_slots"));
    let [shop, rewards] = side_lists_read(state, extra)?;
    // The reward screen's list behind the current screen.
    if screen != CurrentScreen::CombatReward {
        match rewards {
            Some(items) => {
                g.ui.combat_reward.rewards = screen_rewards(g, items, slots, &side_card)
                    .map_err(|e| e.at("(extras).screens.combat_reward.rewards"))?;
            }
            None if scope.at_room() => {
                return Err(LoadError::unsupported(
                    "the side value `screens.combat_reward.rewards` is absent",
                ));
            }
            None => {}
        }
    }
    // A closed grid's selection that no consumer has taken is not in the state.
    let grid = side_value(extra, "screens").and_then(|s| side_value(s, "grid"));
    if screen != CurrentScreen::Grid {
        match grid.and_then(|v| side_value(v, "selected_count")) {
            Some(n) => {
                if as_i32(n).map_err(|e| e.at("(extras).screens.grid.selected_count"))? != 0 {
                    return Err(LoadError::unsupported(
                        "a closed grid's selection still held (docs/DEVIATIONS.md §7)",
                    ));
                }
            }
            None if scope.at_room() => {
                return Err(LoadError::unsupported(
                    "the side value `screens.grid.selected_count` is absent",
                ));
            }
            None => {}
        }
    }
    match screen {
        CurrentScreen::None | CurrentScreen::Map => {}
        CurrentScreen::Shop => {
            g.ui.shop_screen = shop_screen(key(u, "shop").map_err(|e| e.at("ui"))?, &state_card)
                .map_err(|e| e.at("ui.shop"))?;
        }
        CurrentScreen::CombatReward => {
            let at = |e: LoadError| e.at("ui.combat_reward");
            let r = key(u, "combat_reward").map_err(|e| e.at("ui"))?;
            let items = screen_rewards(g, key(r, "rewards").map_err(at)?, slots, &state_card)
                .map_err(|e| at(e.at("rewards")))?;
            let s = &mut g.ui.combat_reward;
            s.rewards = items;
            s.has_taken_all = boolean(r, "has_taken_all").map_err(at)?;
            s.label_override = boolean(r, "label_override").map_err(at)?;
            s.mug = boolean(r, "mug").map_err(at)?;
            s.smoke = boolean(r, "smoke").map_err(at)?;
        }
        CurrentScreen::CardReward => {
            let at = |e: LoadError| e.at("ui.card_reward");
            let r = key(u, "card_reward").map_err(|e| e.at("ui"))?;
            let has_bowl = g.player.relics.iter().any(|r| r.id == RelicId::SingingBowl);
            let s = &mut g.ui.card_reward;
            s.choose_one = boolean(r, "choose_one").map_err(at)?;
            s.codex = boolean(r, "codex").map_err(at)?;
            s.discovery_mode = boolean(r, "discovery").map_err(at)?;
            s.draft = boolean(r, "draft").map_err(at)?;
            s.skip_hidden = boolean(r, "skip_hidden").map_err(at)?;
            s.skippable = boolean(r, "skippable").map_err(at)?;
            if s.choose_one || s.codex || s.draft || s.discovery_mode != (scope == Scope::Fight) {
                return Err(at(LoadError::unsupported("unrecognized card reward mode")));
            }
            s.reward_group = cx
                .cards(key(r, "reward_group").map_err(at)?)
                .map_err(|e| at(e.at("reward_group")))?;
            s.discovery_card = cx
                .card_opt(key(r, "discovery_card").map_err(at)?)
                .map_err(|e| at(e.at("discovery_card")))?;
            // `bowlButton.isHidden` is not in the state: `open` and `reopen` show the button
            // exactly while Singing Bowl is held (J:screens/CardRewardScreen.java:517-519,
            // 477-484), a pick or the button's own click closes the screen, and no relic is
            // gained or lost while it is up. One exception in the source: the first-time
            // POWER_TIP (:538-549: a reward with a Power card on a profile that never saw the
            // tip) hides the skip and the bowl buttons together; the bridge's profile is pinned
            // with the tip seen (data/profile: `POWER_TIP`), and the skip button's flag, which
            // the state holds, covers it all the same: no path shows the bowl button with the
            // skip button hidden. `skipButton.screenDisabled` only delays a skip's click by one
            // update (J:ui/buttons/SkipCardButton.java:42-72): not state.
            s.bowl_hidden = s.discovery_mode || !has_bowl || s.skip_hidden;
            s.skip_screen_disabled = false;
            // `rItem`: the state says whether it is set, the side value which item it is.
            let item = side_value(extra, "screens")
                .and_then(|x| side_value(x, "card_reward"))
                .and_then(|x| side_value(x, "r_item"));
            let r_item = match (boolean(r, "r_item").map_err(at)?, item) {
                (false, _) => None,
                (true, None) => {
                    return Err(at(LoadError::unsupported(
                        "a reward item's cards and no side value `screens.card_reward.r_item`",
                    )));
                }
                (true, Some(i)) => {
                    let i = as_i32(i)
                        .ok()
                        .and_then(|i| usize::try_from(i).ok())
                        .filter(|&i| {
                            g.ui.combat_reward.rewards.get(i).is_some_and(|it| {
                                it.ty == RewardType::Card
                                    && it.cards == g.ui.card_reward.reward_group
                            })
                        })
                        .ok_or_else(|| {
                            LoadError::bad("not the reward screen's item of these cards")
                                .at("(extras).screens.card_reward.r_item")
                        })?;
                    Some(i)
                }
            };
            g.ui.card_reward.r_item = r_item;
        }
        CurrentScreen::BossReward => {
            let at = |e: LoadError| e.at("ui.boss_relic");
            let r = key(u, "boss_relic").map_err(|e| e.at("ui"))?;
            let s = &mut g.ui.boss_relic;
            s.cancel_hidden = boolean(r, "cancel_hidden").map_err(at)?;
            s.is_done = boolean(r, "is_done").map_err(at)?;
            // New relic objects, not obtained (`BossRelicSelectScreen.open`).
            s.relics = array(r, "relics")
                .map_err(at)?
                .iter()
                .map(|id| relic_id(id).map(Relic::make_copy))
                .collect::<Res<_>>()
                .map_err(|e| at(e.at("relics")))?;
        }
        CurrentScreen::Grid => {
            load_grid(g, key(u, "grid").map_err(|e| e.at("ui"))?, grid, cx)
                .map_err(|e| e.at("ui.grid"))?;
        }
        CurrentScreen::HandSelect => {
            let at = |e: LoadError| e.at("ui.hand_select");
            let r = key(u, "hand_select").map_err(|e| e.at("ui"))?;
            hand_select_flags(g, r).map_err(at)?;
            g.ui.hand_select.selected = cx
                .cards(key(r, "selected").map_err(at)?)
                .map_err(|e| at(e.at("selected")))?;
        }
        other => {
            return Err(
                LoadError::unsupported(format!("screen {}", other.java_name())).at("ui.screen"),
            );
        }
    }
    // `CampfireUI.hideStuffTimer` is not in the state: it counts down from an option's click
    // until `hidden` turns true (J:rooms/CampfireUI.java:132-136), and is new again before a
    // click and after `reopen`. Between the two (a Smith's or Toke's grid opens there, and
    // their effect completes the room only once `hidden` is set) the side value tells it.
    if let Some(c) = g.room.campfire.as_mut() {
        match side_value(extra, "campfire_hide_timer") {
            Some(t) => {
                // 0.5 at most (its start, J:rooms/CampfireUI.java:38) and only ever counted
                // down; a value that is no number, or above its start, would never set
                // `hidden`, and the Smith's or Toke's effect then never completes the room.
                let at = |e: LoadError| e.at("(extras).campfire_hide_timer");
                let t = as_f32(t).map_err(at)?;
                if !(t.is_finite() && t <= 0.5) {
                    return Err(at(LoadError::bad(format!(
                        "{t} is no value of a timer counted down from 0.5"
                    ))));
                }
                c.hide_stuff_timer = t.to_bits();
            }
            None if scope.at_room() && c.something_selected && !c.hidden => {
                return Err(LoadError::unsupported(
                    "a rest site's option chosen, its buttons not hidden yet, and no side \
                     value `campfire_hide_timer`",
                )
                .at("room.campfire"));
            }
            None => {}
        }
    }
    if g.room.class == RoomClass::ShopRoom {
        // The stock behind the current screen.
        if screen != CurrentScreen::Shop {
            match shop {
                Some(v) => {
                    g.ui.shop_screen =
                        shop_screen(v, &side_card).map_err(|e| e.at("(extras).screens.shop"))?;
                }
                None if scope.at_room() => {
                    return Err(LoadError::unsupported(
                        "the side value `screens.shop` (the stock behind the screen) is absent",
                    ));
                }
                None => {}
            }
        }
        // Not Java: whether the stock has been shown (`Shop::screen_opened`). The screen up, or
        // waiting behind the current one, says so; else the side value, else a replica that saw
        // it open in this room, else "not shown" (nothing reaches the env that the player has
        // not seen), named. Decided wherever a stock is held: at a room's decision, and between
        // rooms when the side values give the stock (a player can leave the merchant's room
        // without ever opening the shop). Between rooms with no stock given (an older mod's
        // side values) the flag keeps "shown": there is nothing to hide, and the room is being
        // left ([`load_room`]).
        let seen = side_value(extra, "shop_seen");
        let up = screen == CurrentScreen::Shop || g.ui.previous_screen == Some(CurrentScreen::Shop);
        if let Some(sh) = g.room.shop.as_mut()
            && (scope.at_room() || shop.is_some())
        {
            sh.screen_opened = match seen {
                _ if up => true,
                Some(v) => as_bool(v).map_err(|e| e.at("(extras).shop_seen"))?,
                None if hints.get("shop_seen").and_then(Value::as_bool) == Some(true) => true,
                None => {
                    approximate.push("shop.seen");
                    false
                }
            };
        }
    }
    Ok(())
}

/// The action suspended behind a fight's card offer (`DiscoveryAction`, `ChooseOneColorless`; the
/// screen's own `customCombatOpen`), read once the screen's three cards are. It has generated them
/// already (its first update): its `duration` as the state gives it, less than a new one's, keeps
/// the next update from drawing a second offer. Written by colonbiya1214 (the public repository's
/// pull request #14), as the first kinds of [`load_waiting`] are.
fn load_offer(g: &Game, record: &Value) -> Res<Action> {
    use crate::actions::unique::discovery_action::DiscoveryAction;
    use crate::actions::utility::choose_one_colorless::ChooseOneColorless;

    let screen = &g.ui.card_reward;
    let fields = key(record, "f")?;
    if !screen.discovery_mode
        || screen.reward_group.len() != 3
        || screen.discovery_card.is_some()
        || boolean(record, "is_done")?
        || boolean(fields, "retrieveCard")?
    {
        return Err(LoadError::unsupported("a card choice already resolving"));
    }
    let amount = int(record, "amount")?;
    let mut action = match string(record, "class")? {
        "actions.utility.ChooseOneColorless" if amount == 1 && !screen.skippable => {
            Action::ChooseOneColorless(ChooseOneColorless::new())
        }
        "actions.unique.DiscoveryAction" if matches!(amount, 1 | 2) => {
            let colorless = boolean(fields, "returnColorless")?;
            let choice = match key(fields, "cardType")? {
                Value::Null if !screen.skippable => {
                    DiscoveryAction::new_colorless(colorless, amount)
                }
                ty if screen.skippable && !colorless => {
                    let ty = constant(as_str(ty)?, CardType::from_java_name, "card type")?;
                    DiscoveryAction::new_typed(ty, amount)
                }
                _ => return Err(LoadError::bad("inconsistent Discovery choice")),
            };
            Action::Discovery(choice)
        }
        other => {
            return Err(LoadError::unsupported(format!(
                "a card choice behind {other}"
            )));
        }
    };
    let duration = float(record, "duration")?;
    let base = action.base_mut().expect("choice action has a base");
    if !duration.is_finite() || duration >= base.duration {
        return Err(LoadError::unsupported("card offer has not opened"));
    }
    base.duration = duration;
    Ok(action)
}

/// Gambling Chip's action suspended behind its hand selection (`GamblingChipAction`, on the
/// screen it opened: `open(TEXT[0], 99, true, true)`, J:actions/unique/GamblingChipAction.java:
/// 32-41), read once the screen is. Its first update has run: its `duration` as the state gives
/// it, under a new one's 0.5, keeps the next update from opening the screen again. Gambler's
/// Brew's is the same class (`notchip`): taken alike where the reader knows what waits behind it.
fn load_chip(g: &Game, record: &Value, cx: &LoadCx<'_>) -> Res<Action> {
    let s = &g.ui.hand_select;
    let a = chip_action(record, cx)?;
    if s.num_cards_to_select != 99 || !s.any_number || !s.can_pick_zero || s.were_cards_retrieved {
        return Err(LoadError::unsupported(
            "a hand selection that is not Gambling Chip's",
        ));
    }
    if a.base.is_done || !a.base.duration.is_finite() || a.base.duration >= 0.5 {
        return Err(LoadError::unsupported("a hand selection not opened yet"));
    }
    Ok(Action::GamblingChip(a))
}

/// A `GamblingChipAction`'s record.
fn chip_action(record: &Value, cx: &LoadCx<'_>) -> Res<GamblingChipAction> {
    let f = key(record, "f")?;
    Ok(GamblingChipAction {
        base: action_base(record, cx)?,
        p: cx.creature(key(f, "p")?)?,
        notchip: boolean(f, "notchip")?,
    })
}

/// The base fields of an action's record (canonical_state.md §10), all of them in it.
fn action_base(r: &Value, cx: &LoadCx<'_>) -> Res<ActionBase> {
    let name = |k: &str| -> Res<Option<&str>> {
        match key(r, k)? {
            Value::Null => Ok(None),
            v => as_str(v).map(Some).map_err(|e| e.at(k)),
        }
    };
    Ok(ActionBase {
        duration: float(r, "duration")?,
        start_duration: float(r, "start_duration")?,
        action_type: name("action_type")?
            .map(|s| constant(s, ActionType::from_java_name, "ActionType"))
            .transpose()?,
        damage_type: name("damage_type")?
            .map(|s| constant(s, DamageType::from_java_name, "DamageType"))
            .transpose()?,
        is_done: boolean(r, "is_done")?,
        amount: int(r, "amount")?,
        target: cx.creature(key(r, "target")?).map_err(|e| e.at("target"))?,
        source: cx.creature(key(r, "source")?).map_err(|e| e.at("source"))?,
    })
}

/// One action waiting behind a fight's offer or Gambling Chip's selection: the kinds a relic
/// queues at a fight's start (Toolbox's offer comes before the opening draw, so all of theirs
/// wait behind it; J:relics/*.java `atBattleStartPreDraw`, `atBattleStart`, `atTurnStart`,
/// `atTurnStartPostDraw`; Blood Vial's and Pantograph's heals go to the queue's top and are over
/// before it) and a drawn Doubt's, each rebuilt from its record alone, never through
/// its constructor (which reads the game as it stood when the action was queued); any other
/// refused by name (a played Discovery's own `UseCardAction`).
fn load_waiting(g: &mut Game, record: &Value, cx: &LoadCx<'_>) -> Res<Action> {
    use crate::actions::common::apply_power_action::ApplyPowerAction;
    use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
    use crate::actions::common::draw_card_action::DrawCardAction;
    use crate::actions::common::enable_end_turn_button_action::EnableEndTurnButtonAction;
    use crate::actions::common::gain_block_action::GainBlockAction;
    use crate::actions::common::gain_energy_action::GainEnergyAction;
    use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
    use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
    use crate::actions::common::set_dont_trigger_action::SetDontTriggerAction;
    use crate::actions::common::upgrade_random_card_action::UpgradeRandomCardAction;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::actions::utility::sfx_action::SfxAction;

    let class = string(record, "class")?;
    if let Some(kind) = CosmeticClass::ALL
        .into_iter()
        .find(|c| c.java_class() == class)
    {
        return Ok(Action::cosmetic(kind));
    }
    let fields = key(record, "f")?;
    let amount = int(record, "amount")?;
    let mut action = match class {
        "actions.common.DrawCardAction" if key(fields, "followUpAction")?.is_null() => {
            let source = cx.creature(key(record, "source")?)?;
            let mut draw = DrawCardAction::new(g, source, amount, false);
            draw.clear_draw_history = boolean(fields, "clearDrawHistory")?;
            draw.shuffle_check = boolean(fields, "shuffleCheck")?;
            Action::DrawCard(draw)
        }
        "actions.common.EnableEndTurnButtonAction" => {
            Action::EnableEndTurnButton(EnableEndTurnButtonAction::new())
        }
        "actions.common.GainBlockAction" => {
            let target = cx.creature(key(record, "target")?)?;
            let source = cx.creature(key(record, "source")?)?;
            Action::GainBlock(GainBlockAction::new(target, source, amount))
        }
        "actions.common.GainEnergyAction" => {
            Action::GainEnergy(GainEnergyAction::new(int(fields, "energyGain")?))
        }
        ApplyPowerAction::CLASS => {
            // The power's owner is not in its record: every relic's is its target's
            // (`new ApplyPowerAction(p, p, new StrengthPower(p, 1), 1)`).
            let base = action_base(record, cx)?;
            let owner = base
                .target
                .ok_or_else(|| LoadError::unsupported("a power for no creature"))?;
            let p = load_power(key(fields, "powerToApply")?, owner, cx)
                .map_err(|e| e.at("f.powerToApply"))?;
            Action::ApplyPower(ApplyPowerAction {
                base,
                power_to_apply: g.powers.alloc(p),
                starting_duration: float(fields, "startingDuration")?,
            })
        }
        UpgradeRandomCardAction::CLASS => Action::UpgradeRandomCard(UpgradeRandomCardAction {
            base: action_base(record, cx)?,
        }),
        SfxAction::CLASS => Action::Sfx(SfxAction {
            base: action_base(record, cx)?,
        }),
        SetDontTriggerAction::CLASS => Action::SetDontTrigger(SetDontTriggerAction {
            base: action_base(record, cx)?,
            card: cx.card(key(fields, "card")?)?,
            trigger: boolean(fields, "trigger")?,
        }),
        GamblingChipAction::CLASS => Action::GamblingChip(chip_action(record, cx)?),
        MakeTempCardInHandAction::CLASS => Action::MakeTempCardInHand(MakeTempCardInHandAction {
            base: action_base(record, cx)?,
            c: cx.card(key(fields, "c")?)?,
            is_other_card_in_center: boolean(fields, "isOtherCardInCenter")?,
            same_uuid: boolean(fields, "sameUUID")?,
        }),
        MakeTempCardInDrawPileAction::CLASS => {
            Action::MakeTempCardInDrawPile(MakeTempCardInDrawPileAction {
                base: action_base(record, cx)?,
                card_to_make: cx.card(key(fields, "cardToMake")?)?,
                random_spot: boolean(fields, "randomSpot")?,
                auto_position: boolean(fields, "autoPosition")?,
                to_bottom: boolean(fields, "toBottom")?,
                x: float(fields, "x")?,
                y: float(fields, "y")?,
            })
        }
        DamageAllEnemiesAction::CLASS => Action::DamageAllEnemies(DamageAllEnemiesAction {
            base: action_base(record, cx)?,
            damage: match key(fields, "damage")? {
                Value::Null => None,
                v => {
                    let xs = as_arr(v)?.iter().map(as_i32).collect::<Res<Vec<i32>>>();
                    Some(
                        g.damage_arrays
                            .from_slice(&xs.map_err(|e| e.at("f.damage"))?),
                    )
                }
            },
            base_damage: int(fields, "baseDamage")?,
            first_frame: boolean(fields, "firstFrame")?,
            utilize_base_damage: boolean(fields, "utilizeBaseDamage")?,
        }),
        // A relic's own anonymous action (`relics.RedSkull$1`): the held relic's.
        other if other.starts_with("relics.") => {
            let own = (0..g.player.relics.len())
                .filter_map(|i| relics::battle_start_action(g, i))
                .find(|a| a.class() == other);
            let mut own = own.ok_or_else(|| {
                LoadError::unsupported(format!("queued action {other} behind a selection"))
            })?;
            *own.base_mut().expect("a relic's action has a base") = action_base(record, cx)?;
            own
        }
        other => {
            return Err(LoadError::unsupported(format!(
                "queued action {other} behind a selection"
            )));
        }
    };
    let base = action.base_mut().expect("queued action has a base");
    base.duration = float(record, "duration")?;
    base.start_duration = float(record, "start_duration")?;
    Ok(action)
}

/// `am` (canonical_state.md §10). Only restore a queue for a recognized suspended offer or
/// selection.
fn load_am(g: &mut Game, a: &Value, cx: &LoadCx<'_>) -> Res<()> {
    if !array(a, "card_queue")?.is_empty() {
        return Err(LoadError::unsupported("a queued card").at("card_queue"));
    }
    let phase = match string(a, "phase")? {
        "WAITING_ON_USER" => AmPhase::WaitingOnUser,
        "EXECUTING_ACTIONS" => AmPhase::ExecutingActions,
        other => return Err(LoadError::bad(format!("no Phase {other:?}")).at("phase")),
    };
    let mut am = ActionManager {
        phase,
        ..ActionManager::default()
    };
    let current = key(a, "current")?;
    let offer = g.ui.screen == CurrentScreen::CardReward && g.ui.card_reward.discovery_mode;
    if offer || g.ui.screen == CurrentScreen::HandSelect {
        let action = if offer {
            load_offer(g, current)
        } else {
            load_chip(g, current, cx)
        };
        am.current = Some(action.map_err(|e| e.at("current"))?);
        for (name, queue) in [
            ("actions", &mut am.actions),
            ("pre_turn_actions", &mut am.pre_turn_actions),
        ] {
            for next in array(a, name)? {
                queue.push_back(load_waiting(g, next, cx).map_err(|e| e.at(name))?);
            }
        }
    } else if !current.is_null()
        || !array(a, "actions")?.is_empty()
        || !array(a, "pre_turn_actions")?.is_empty()
    {
        return Err(LoadError::unsupported("an action in progress or queued").at("current"));
    }
    am.has_control = boolean(a, "has_control")?;
    am.turn_has_ended = boolean(a, "turn_has_ended")?;
    am.using_card = boolean(a, "using_card")?;
    am.monster_attacks_queued = boolean(a, "monster_attacks_queued")?;
    am.turn = int(a, "turn")?;
    am.total_discarded_this_turn = int(a, "total_discarded_this_turn")?;
    am.damage_received_this_turn = int(a, "damage_received_this_turn")?;
    am.damage_received_this_combat = int(a, "damage_received_this_combat")?;
    am.hp_loss_this_combat = int(a, "hp_loss_this_combat")?;
    am.player_hp_last_turn = int(a, "player_hp_last_turn")?;
    am.energy_gained_this_combat = int(a, "energy_gained_this_combat")?;
    am.previous = match key(a, "previous")? {
        Value::Null => None,
        v => {
            let class = as_str(v).map_err(|e| e.at("previous"))?;
            Some(
                crate::actions::class_decls()
                    .into_iter()
                    .map(|d| d.0)
                    .find(|&c| c == class)
                    .ok_or_else(|| {
                        LoadError::bad(format!("no action class {class:?}")).at("previous")
                    })?,
            )
        }
    };
    for m in array(a, "monster_queue")? {
        let m = cx
            .monster(m)
            .map_err(|e| e.at("monster_queue"))?
            .ok_or_else(|| LoadError::bad("null").at("monster_queue"))?;
        am.monster_queue.push_back(m);
    }
    am.cards_played_this_turn = cx
        .cards(key(a, "cards_played_this_turn")?)
        .map_err(|e| e.at("cards_played_this_turn"))?;
    am.cards_played_this_combat = cx
        .cards(key(a, "cards_played_this_combat")?)
        .map_err(|e| e.at("cards_played_this_combat"))?;
    am.last_card = cx
        .card_opt(key(a, "last_card")?)
        .map_err(|e| e.at("last_card"))?;
    for k in [
        "orbs_channeled_this_combat",
        "orbs_channeled_this_turn",
        "unique_stances_this_combat",
        "mantra_gained",
    ] {
        if a.get(k).is_some() {
            return Err(LoadError::unsupported("another character's combat counters").at(k));
        }
    }
    g.am = am;
    Ok(())
}

/// `effects` (canonical_state.md §11): none may be pending, but a rest site's Smith or Toke
/// effect waiting on the grid it opened (the one logic effect a decision can stand under:
/// `vfx::Effect::waits_on_grid`), whose record holds all of it.
fn load_effects(g: &mut Game, e: &Value) -> Res<()> {
    let mut fx = EffectLists::default();
    let grid = g.ui.screen == CurrentScreen::Grid && g.room.class == RoomClass::RestRoom;
    for (k, list) in [
        ("list", &mut fx.list),
        ("queue", &mut fx.queue),
        ("top_level", &mut fx.top_level),
        ("top_level_queue", &mut fx.top_level_queue),
    ] {
        for r in array(e, k)? {
            let one = || -> Res<Effect> {
                let class = string(r, "class")?;
                let smith = Effect::CampfireSmith {
                    duration: 0,
                    opened_screen: true,
                };
                let toke = Effect::CampfireToke {
                    duration: 0,
                    opened_screen: true,
                };
                let is_smith = class == smith.java_class();
                if !grid || !(is_smith || class == toke.java_class()) {
                    return Err(LoadError::unsupported(format!(
                        "a pending effect ({class})"
                    )));
                }
                let f = key(r, "f")?;
                let duration = float(f, "duration").map_err(|e| e.at("f"))?;
                if !boolean(f, "openedScreen").map_err(|e| e.at("f"))? {
                    return Err(LoadError::unsupported(
                        "a rest site's effect that has not opened its grid",
                    ));
                }
                // Counted down from 1.5, and the grid opens once it is below 1.0
                // (J:vfx/campfire/CampfireSmithEffect.java:24, 55; CampfireTokeEffect.java:23,
                // 49): any other value is no state of the effect (one that is no number would
                // never end it).
                if !(duration.is_finite() && duration < 1.0) {
                    return Err(LoadError::bad(format!(
                        "{duration} is no duration of an effect that has opened its grid"
                    ))
                    .at("f.duration"));
                }
                let duration = duration.to_bits();
                Ok(if is_smith {
                    Effect::CampfireSmith {
                        duration,
                        opened_screen: true,
                    }
                } else {
                    Effect::CampfireToke {
                        duration,
                        opened_screen: true,
                    }
                })
            };
            list.push(one().map_err(|e| e.at(k))?);
        }
    }
    g.fx = fx;
    Ok(())
}

/// Which kind of state a state in scope is ([`in_scope`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    /// The map up over a complete room.
    Between,
    /// A fight's turn or a recognized card offer with its queue.
    Fight,
    /// A room's own decision outside a fight: no screen up, or one of the room's screens.
    Room,
    /// An event's dialog (Neow's included) in its room outside a fight, of a class whose dialog
    /// the engine rebuilds ([`events::relabels`]), or a screen over Neow's dialog: a room's own
    /// decision, which also needs the event's labels rebuilt ([`events::relabel`]).
    Event,
}

impl Scope {
    /// A room's own decision outside a fight ([`Scope::Room`], [`Scope::Event`]): what such a
    /// decision reads beside the state (the buttons, the lists behind the current screen) must
    /// come with the side values.
    fn at_room(self) -> bool {
        matches!(self, Scope::Room | Scope::Event)
    }
}

/// The decision kinds a room's own decision outside a fight may be ([`Scope::Room`]).
fn room_kind_in_scope(kind: DecisionKind) -> bool {
    matches!(
        kind,
        DecisionKind::Shop
            | DecisionKind::CombatReward
            | DecisionKind::CardReward
            | DecisionKind::BossRelic
            | DecisionKind::Campfire
            | DecisionKind::Chest
            | DecisionKind::DeckSelect
            // A done room's Proceed.
            | DecisionKind::Map
    )
}

/// The decision kinds an event's room may stand at in [`Scope::Event`]: the dialog (NEOW, EVENT)
/// and its supported card pickers and reward screens.
fn event_kind_in_scope(kind: DecisionKind) -> bool {
    matches!(
        kind,
        DecisionKind::Neow
            | DecisionKind::Event
            | DecisionKind::MatchGame
            | DecisionKind::CombatReward
            | DecisionKind::CardReward
            | DecisionKind::DeckSelect
    )
}

/// The decision kinds a loaded game may stand at: the map between rooms (or a done room's
/// Proceed), a fight's turn or the selections it can open on, and a room's own decisions in scope
/// (an event's dialog among them).
pub fn kind_in_scope(kind: DecisionKind) -> bool {
    matches!(
        kind,
        DecisionKind::Map
            | DecisionKind::CombatTurn
            | DecisionKind::CardChoice
            | DecisionKind::HandSelect
    ) || room_kind_in_scope(kind)
        || event_kind_in_scope(kind)
}

/// The states this reader takes (module docs "Scope"), told by the state's own fields before
/// anything is built:
/// - the map up over a complete room;
/// - a fight under way with no screen up;
/// - outside a fight, by the room's class and the screen: the merchant's room with no screen
///   up, and its shop screen; the reward screen (after a fight, from a chest, a relic's), the
///   card reward opened from it or by a rest site's Dream Catcher, and the boss relics, in every
///   room but an event's or Neow's; with no screen up, a rest site's options, a chest (closed,
///   or open), and a done room's Proceed; a grid over master-deck cards or new ones (the
///   campfire's Smith and Toke with their effect waiting, the shop's purge, a relic's pick,
///   the confirmation grid). No screen may wait behind the current one but the reward screen
///   or the shop (a grid over the boss relics is refused: their list is not in the state);
/// - in an event's room, the reward screen (its card rewards, a grid over it) of the seven
///   classes whose Proceed opens the map (the fights' events and the Lab), once the room is
///   complete: the event is over;
/// - in an event's or Neow's room in phase EVENT, with no screen up, the dialog of a class
///   whose dialog the engine rebuilds (the classes with `RELABEL`, [`events::relabels`], Neow
///   among them), and the screens over Neow's dialog (its grids, its cards, its potions' reward
///   screen) ([`Scope::Event`]). The state holds the dialog's buttons as their disabled flags
///   alone; the class rebuilds their labels and numbers for the page the state stands at, or
///   refuses the page, and the rebuilt buttons must be the state's ([`events::relabel`]).
///   Neow's two save points are both taken: the run's start (`floor00_enter_neow`, screen 1)
///   and after its choice (`floor00_after_neow`: `new NeowRoom(true)`, J:neow/NeowEvent.java:
///   104-108, screen 99 with no rewards, which the engine's own run never holds).
///
/// Everything else is refused: a screen up in a fight but a card offer or Gambling Chip's hand
/// selection (an action is suspended behind it), a room's decision not listed, a dialog's page its class does not rebuild or a
/// screen over it that is not the one its page opened. Whether the state is at a decision
/// (no death, escape or relic pending, no turn ending, the Proceed button out) the loaded game
/// tells itself: [`load`] ends with the engine's own decision test.
fn in_scope(state: &Value) -> Res<Scope> {
    let scope = scope_of(state)?;
    // A screen waiting behind the current one is reopened with its contents when the current
    // one closes (`openPreviousScreen`): outside the map between rooms those must come with the
    // state, which they do for the reward screen and the shop (the side values'), not for the
    // boss relics or any other.
    if scope.at_room() {
        match key(key(state, "ui")?, "previous_screen")? {
            Value::Null => {}
            v if matches!(v.as_str(), Some("COMBAT_REWARD" | "SHOP")) => {}
            v => {
                return Err(LoadError::unsupported(format!(
                    "a screen waiting behind the current one whose contents are not in the \
                     state ({})",
                    as_str(v).map_err(|e| e.at("ui.previous_screen"))?
                ))
                .at("ui.previous_screen"));
            }
        }
    }
    Ok(scope)
}

/// [`in_scope`] by the screen, the room's phase and its class.
fn scope_of(state: &Value) -> Res<Scope> {
    let room = key(state, "room")?;
    let phase = string(room, "phase").map_err(|e| e.at("room"))?;
    let class = string(room, "class").map_err(|e| e.at("room"))?;
    let screen = string(key(state, "ui")?, "screen").map_err(|e| e.at("ui"))?;
    match (screen, phase) {
        ("MAP", "COMPLETE") => {
            // The map a player opens over a screen that still waits (the top panel's button over a
            // card reward, a grid, the shop, the boss relics: `previousScreen` is that screen,
            // J:ui/panels/TopPanel.java:838-884) is not the map between rooms: the state holds a
            // screen's contents only while it is the current one. Proceed's own value is
            // COMBAT_REWARD (J:ui/buttons/ProceedButton.java:128-130).
            match key(key(state, "ui")?, "previous_screen")? {
                Value::Null => Ok(Scope::Between),
                v if as_str(v).map_err(|e| e.at("ui.previous_screen"))? == "COMBAT_REWARD" => {
                    Ok(Scope::Between)
                }
                v => Err(LoadError::unsupported(format!(
                    "the map over a waiting screen ({})",
                    as_str(v)?
                ))
                .at("ui.previous_screen")),
            }
        }
        ("NONE" | "CARD_REWARD" | "HAND_SELECT", "COMBAT") => {
            // Every other hand selection is a played card's or the turn's end, its own
            // `UseCardAction` or the monsters' turn behind it: no save opens on one.
            if screen == "HAND_SELECT" {
                let current = key(key(state, "am")?, "current").map_err(|e| e.at("am"))?;
                let behind = current.get("class").and_then(Value::as_str);
                if behind != Some(GamblingChipAction::CLASS) {
                    return Err(LoadError::unsupported(format!(
                        "screen {screen} in a fight, {} suspended behind it",
                        behind.unwrap_or("nothing")
                    ))
                    .at("ui.screen"));
                }
            }
            if boolean(room, "is_battle_over").map_err(|e| e.at("room"))?
                || boolean(room, "combat_start_pending").map_err(|e| e.at("room"))?
            {
                return Err(LoadError::unsupported("a fight starting or over").at("room"));
            }
            Ok(Scope::Fight)
        }
        ("MAP", _) => Err(
            LoadError::unsupported(format!("the map over a room in phase {phase}"))
                .at("room.phase"),
        ),
        (_, "COMBAT") => Err(LoadError::unsupported(format!(
            "screen {screen} in a fight (an action is suspended behind it)"
        ))
        .at("ui.screen")),
        (_, _)
            if [RoomClass::EventRoom, RoomClass::NeowRoom]
                .iter()
                .any(|c| c.java_class() == class) =>
        {
            let event = room
                .get("event")
                .and_then(|e| e.get("class"))
                .and_then(Value::as_str);
            // Some events mark the room complete before the picker closes. Its
            // underlying page is still needed to consume the answer and leave.
            // events::relabel checks the stored page, grid flags and disabled choices.
            let relabelled = EventId::ALL
                .iter()
                .find(|id| Some(id.java_class()) == event)
                .filter(|&&id| events::relabels(id));
            if let Some(&id) = relabelled {
                let completed_picker = phase == "COMPLETE"
                    && matches!(
                        id,
                        EventId::UpgradeShrine
                            | EventId::NoteForYourself
                            | EventId::SensoryStone
                            | EventId::TheWomanInBlue
                            | EventId::WheelOfChange
                            | EventId::CursedTome
                    );
                match screen {
                    "NONE" | "GRID" if phase == "EVENT" || completed_picker => {
                        return Ok(Scope::Event);
                    }
                    "CARD_REWARD" | "COMBAT_REWARD"
                        if (id == EventId::Neow && phase == "EVENT") || completed_picker =>
                    {
                        return Ok(Scope::Event);
                    }
                    _ => {}
                }
            }
            // The reward screen of an event that is over: Proceed opens the map for seven
            // classes (J:ui/buttons/ProceedButton.java:117-131: the fights' events and the
            // Lab), so their dialog is not shown again; every other class's closes back to
            // its dialog.
            let to_map = [
                EventId::Mushrooms,
                EventId::MaskedBandits,
                EventId::DeadAdventurer,
                EventId::Lab,
                EventId::Colosseum,
                EventId::MysteriousSphere,
                EventId::MindBloom,
            ]
            .iter()
            .any(|e| Some(e.java_class()) == event);
            if to_map
                && phase == "COMPLETE"
                && matches!(screen, "COMBAT_REWARD" | "CARD_REWARD" | "GRID")
            {
                return Ok(Scope::Room);
            }
            Err(LoadError::unsupported(format!(
                "an event's room outside a fight ({}, screen {screen}, phase {phase}): its \
                 dialog is not in the state",
                event.unwrap_or("no event")
            ))
            .at("room.class"))
        }
        ("NONE" | "SHOP", _) if class == RoomClass::ShopRoom.java_class() => Ok(Scope::Room),
        ("COMBAT_REWARD" | "CARD_REWARD" | "BOSS_REWARD", _) => Ok(Scope::Room),
        ("GRID", _) => Ok(Scope::Room),
        // A rest site, a chest's room, a fight's room once it is over (the Act-3 boss's, which
        // drops nothing): the options, the chest, or Proceed.
        ("NONE", _)
            if [
                RoomClass::RestRoom,
                RoomClass::TreasureRoom,
                RoomClass::TreasureRoomBoss,
                RoomClass::MonsterRoom,
                RoomClass::MonsterRoomElite,
                RoomClass::MonsterRoomBoss,
            ]
            .iter()
            .any(|c| c.java_class() == class) =>
        {
            Ok(Scope::Room)
        }
        ("NONE", _) => Err(LoadError::unsupported(format!(
            "a room's own decision outside a fight (phase {phase}, {class})"
        ))
        .at("room.phase")),
        _ => Err(LoadError::unsupported(format!("screen {screen}")).at("ui.screen")),
    }
}
