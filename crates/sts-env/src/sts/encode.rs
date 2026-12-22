//! The observation encoder of the real game (DESIGN §7.4). It reads the game only through
//! [`PublicView`], so hidden information cannot reach the tables; the non-interference tests
//! (`tests/it/sts_game.rs`) check that on every public buffer.
//!
//! Card table rows: 0..10 are the hand, ungrouped (`pos` = hand index). Rows 10.. follow the DESIGN
//! §7.4 priority: at a GRID_SELECT the grid's groups (the rows its SELECT_CARD actions address,
//! [`grid_keys`]); at a CARD_CHOICE the reward cards (OFFER_CHOICE, one row each in screen order,
//! `pos` = their index: the rows its SELECT_CARD actions address); at a HAND_SELECT the picked
//! cards (SELECTED, in pick order); the cards the select's action holds out of their pile
//! (SET_ASIDE); cards in play (LIMBO); the draw-pile cards whose position is public, ungrouped, top
//! first (`pos` = offset from the top, `pos_known`); then the grouped draw (the rest of it),
//! discard and exhaust piles. A group's key is every public column (with `count` 0, and for a grid
//! the picked flag); `count` is its multiplicity, and the groups of a pile are ordered
//! lexicographically by key, never by pile position. Rows that do not fit are dropped lowest
//! priority first (exhaust, discard, then draw groups) and counted in `scalars.obs_overflow`; grid
//! groups past the table are dropped and masked out ([`super::mask`]) and counted too.
//!
//! **Out of combat** (the act episodes, schema 1.8): the hand rows are empty and rows 10.. are a
//! deck grid's groups (DECK_SELECT: GRID rows with `group` DECK, the rows its SELECT_CARD actions
//! address), then a card reward's cards (CARD_REWARD: OFFER_REWARD, `pos` = screen index, the rows
//! its SELECT_CARD actions address) or the reward screen's card items' cards (COMBAT_REWARD:
//! OFFER_REWARD, `pos` = the card's index in its item, `group` = the item's index; public by
//! decision, DESIGN §7.4) or the shop screen's card slots (SHOP: OFFER_SHOP, `pos` = the slot,
//! `price`, the rows its SELECT_CARD actions address), then the master deck as DECK groups; the
//! piles, the monsters and the
//! powers are not written (the player's hand and piles between combats are the last fight's
//! leftovers, which Java clears at the next `preBattlePrep`). An act episode also writes the
//! `options` table (the decision's own list, in `opt i` order:
//! [`PublicView::for_each_option`]), the `map` table ([`PublicView::for_each_map_node`]) and the
//! meta scalars (`act_boss_id`, `purge_cost`, `event_id`, `event_screen`), and since schema 1.19
//! the `paths` table ([`super::paths`]) and the `bags` table. A combat episode writes none of
//! them, so its observation is what it was. The final act's scalars (schema 1.16:
//! availability, the keys, the facing while Surrounded) are written in every episode kind.
//!
//! **At the CARD_REWARD, SHOP, DECK_SELECT and BOSS_RELIC decisions** (schema 1.22, act and run
//! episodes) the encoder also writes `act_deck` ([`super::act_deck`]), after the rows its actions
//! address: what each legal SELECT_CARD and CHOOSE_OPTION does to the master deck, the relics and
//! the max HP.
//!
//! **The thieves' escrow** (schema 1.24, every episode kind, only with `sts.gold_escrow`:
//! [`EncodeExtra::gold_escrow`]): `monsters.stolen_gold` and `gold_at_risk`
//! ([`super::view::monster_escrow`]).
//!
//! **In combat** (schema 1.21, every episode kind) the encoder also writes `cards_draw` and
//! `next_hand` ([`super::draw`]): fed the hand, the draw-pile cards at a public position and the
//! draw and discard piles' sorted keys as the card rows are written (every card, the ones the
//! table drops included), it puts the draw odds on the draw-pile rows once they are written and
//! samples the next turn's hands; out of combat both tables are zero.
//!
//! **The other characters' state** (schema 2.0, every episode kind): `scalars.character` at every
//! decision; at combat decisions the stance, the last card's type, the Mantra gained and the Frost
//! and Lightning channelled (`scalars` 61-65) and the `orbs` table, all zero out of combat; a
//! select a power's hook opened names the power; the Scry grid's GRID rows are one per shown card
//! with its position.

use super::bags::BagsCache;
use super::paths::Standing;
use super::view::{
    CardPublic, GridView, OptionPublic, PileView, PublicView, SelectScreen, SelectSource,
    put_map_row,
};
use crate::buffers::ObsRow;
use crate::layout::{CARD_ROWS, MAX_HAND, MAX_MONSTERS, MAX_POTIONS, OPTION_ROWS};
use crate::prof::{Lap, Sec};
use crate::schema::{
    BAG_COLS, CARD_B_COLS, CARD_COLS, INTENT_HIDDEN, Loc, MAP_COLS, MAP_ROWS, MONSTER_COLS,
    OPTION_COLS, ORB_COLS, ORB_ROWS, POTION_COLS, POWER_COLS, POWER_ROWS, RELIC_COLS, RELIC_ROWS,
    SelectSourceKind, bg, cb, cc, mc, ob, oc, pc, player_class_code, po, rc, sc, stance_code,
};
use sts_engine::events::OptionRow;
use sts_engine::generated::ids::{EventId, PowerId, RelicId};
use sts_engine::settle::DecisionKind as EngineKind;
use sts_engine::ui::campfire::CampfireOptionKind;

/// A card-table row: the `cards` columns then the `cards_b` columns. Its order is the
/// lexicographic order of the public columns, which orders the groups of a pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardRow {
    pub a: [i16; CARD_COLS],
    pub b: [u8; CARD_B_COLS],
}

impl PartialOrd for CardRow {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CardRow {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Different card ids settle most comparisons before the rest of the row.
        self.a[0]
            .cmp(&other.a[0])
            .then_with(|| self.a[1..].cmp(&other.a[1..]))
            .then_with(|| self.b.cmp(&other.b))
    }
}

/// Reusable buffers of the encoder (no allocation per step once warmed up).
#[derive(Clone, Debug, Default)]
pub struct EncodeScratch {
    keys: Vec<CardRow>,
    grid: Vec<(CardRow, u32)>,
    /// The engine's event option rows (NEOW, EVENT).
    opts: Vec<OptionRow>,
    /// The `paths` pass's per-node records (schema 1.19; about 10 KB since 1.26), unless
    /// `thread_paths`: made at the env's first row with a map (one allocation an env, as `map`
    /// below), so a search-pool slot and a combat episode's env hold none.
    paths: Option<Box<super::paths::PathsScratch>>,
    /// A search-pool slot's (`EnvGame::mark_pool_slot`): the `paths` records live in the worker
    /// thread's cache ([`super::paths::write_per_thread`]).
    thread_paths: bool,
    /// The `map` table's grid part for the env's own grid ([`super::view::EnvMap`], about 2 KB):
    /// made at the env's first row with a map; a search-pool slot writes through its worker
    /// thread's cache instead and never makes one.
    map: Option<Box<super::view::EnvMap>>,
    /// The next-room bags (schema 1.19) and the inputs they came from ([`super::bags`]): an
    /// episode's state, cleared at its start and copied with it.
    bags: BagsCache,
    /// The draw odds and the sampled next-turn hands (schema 1.21, [`super::draw`]): per
    /// observation, nothing kept between observations but the buffers' capacity.
    draw: super::draw::DrawScratch,
    /// The act-deck table's deck and relics (schema 1.22, [`super::act_deck`]): per observation.
    act_deck: super::act_deck::ActDeckScratch,
    /// The key forfeit's `map` and `relics` rows (schema 1.25, [`EncodeScratch::forfeit_node`]):
    /// per step, nothing kept.
    forfeit: ForfeitRows,
}

/// The `map` and `relics` rows [`EncodeScratch::forfeit_node`] writes as [`encode`] does (no
/// allocation: fixed arrays).
#[derive(Clone, Debug)]
struct ForfeitRows {
    map: [u8; MAP_ROWS * MAP_COLS],
    relics: [i16; RELIC_ROWS * RELIC_COLS],
}

impl Default for ForfeitRows {
    fn default() -> Self {
        ForfeitRows {
            map: [0; MAP_ROWS * MAP_COLS],
            relics: [0; RELIC_ROWS * RELIC_COLS],
        }
    }
}

impl EncodeScratch {
    pub fn new() -> EncodeScratch {
        EncodeScratch {
            keys: Vec::with_capacity(128),
            grid: Vec::with_capacity(128),
            opts: Vec::with_capacity(16),
            paths: None,
            thread_paths: false,
            map: None,
            bags: BagsCache::default(),
            draw: super::draw::DrawScratch::new(),
            act_deck: super::act_deck::ActDeckScratch::new(),
            forfeit: ForfeitRows::default(),
        }
    }

    /// The key forfeit's reading of the current node (schema 1.25, `sts::forfeit`): the `map` and
    /// `relics` rows [`encode`] would write for this state (the same writers, [`put_map_row`] and
    /// [`put_relic_row`]), then [`super::paths::current_node`] on them through the encoder's own
    /// records (the per-thread ones in a search-pool slot), with the green key's switch from the
    /// view's final act ([`super::paths::green_from`]). `None` where `paths` shows no current node
    /// (before the act's first map click: [`PublicView::current_map_row`]; row 0 is the root
    /// there since schema 1.26, which is no node: the whole act is ahead). So the forfeit reads
    /// the current node of the `paths` table the network is shown at this decision (its green
    /// key and, of the counts, the drawn-edge record's `rest_none` and `end_event_max`:
    /// [`super::paths::CurrentNode`]).
    pub fn forfeit_node(&mut self, v: &PublicView<'_>) -> Option<super::paths::CurrentNode> {
        let current = v.current_map_row()?;
        let f = &mut self.forfeit;
        if self.thread_paths {
            super::view::write_map_table_per_thread(v, &mut f.map);
        } else {
            f.map.fill(0);
            v.for_each_map_node(|n| put_map_row(&mut f.map, &n));
        }
        f.relics.fill(0);
        for (i, r) in v.relics().enumerate().take(RELIC_ROWS) {
            put_relic_row(&mut f.relics[i * RELIC_COLS..(i + 1) * RELIC_COLS], &r);
        }
        let fa = v.final_act();
        let green = super::paths::green_from(fa.available, fa.emerald, &f.relics);
        // The act's shape as `encode` reads it for `paths::write` (`scalars.act`): the same key.
        let act = super::paths::ActShape::of(v.act());
        Some(if self.thread_paths {
            super::paths::current_node_per_thread(&f.map, current, act, green)
        } else {
            let paths = self.paths.get_or_insert_with(Box::default);
            super::paths::current_node(&f.map, current, act, green, paths)
        })
    }

    /// A search-pool slot's scratch: the `paths` records per worker thread.
    pub fn use_thread_paths(&mut self) {
        self.thread_paths = true;
    }

    /// Forgets the cached bags (an episode's start; [`super::bags`]).
    pub fn clear_bags(&mut self) {
        self.bags.clear();
    }

    /// The cached bags of `src` (an episode's copy; [`super::bags`]).
    pub fn copy_bags_from(&mut self, src: &EncodeScratch) {
        self.bags.copy_from(&src.bags);
    }
}

/// The key of a grid card's row: its public row at GRID with `group` = the pile the grid shows
/// and the picked flag (so picked and unpicked copies are separate rows). A card of the Scry
/// grid (schema 2.0; `pos` is `Some`) also carries its offset from the top of the draw pile with
/// `pos_known`, as a known DRAW row does: every shown card is then a key of its own.
fn grid_key(c: &CardPublic, picked: bool, source: Loc, pos: Option<u32>) -> CardRow {
    let mut r = card_row(c, Loc::Grid, pos.map_or(-1, |p| sat16(p as i32)));
    r.a[cc::GROUP] = source as i16;
    r.b[cb::SELECTED] = picked as u8;
    r.b[cb::POS_KNOWN] = pos.is_some() as u8;
    r
}

/// The grid's cards as `(row key, grid index)`, sorted (into `buf`, cleared first): each run of
/// equal keys is one GRID row, in run order from card row [`MAX_HAND`] on, and the run's first
/// entry is the instance its pick resolves to (DESIGN §7.3: the first unpicked copy in the
/// screen's group order). The encoder and the mask's row mapping both read this, so the rows
/// agree by construction. At the Scry grid every card is a row of its own (its key holds its
/// position), in key order.
pub fn grid_keys(grid: &GridView<'_>, buf: &mut Vec<(CardRow, u32)>) {
    let source = grid.source();
    grid.sorted_entries(buf, |c, picked, pos| grid_key(c, picked, source, pos));
}

/// Encoder inputs that are not game state: the env wrapper's own per-combat counters and the
/// playability of the hand at the current decision (from the legal inputs).
#[derive(Clone, Copy, Debug)]
pub struct EncodeExtra {
    /// HP the player lost this combat (the sum of the `hp_lost` events).
    pub hp_lost_combat: i32,
    /// The player turn of the latest decision (Java's `GameActionManager.turn` there).
    pub turn: i32,
    /// At a COMBAT_TURN decision: hand card `h` has a legal PLAY.
    pub playable: [bool; MAX_HAND],
    /// Whether the game is at a COMBAT_TURN decision.
    pub at_turn: bool,
    /// Card row `r`'s SELECT_CARD action is legal (a select decision's `eligible`).
    pub selectable: [bool; CARD_ROWS],
    /// SKIP is legal (`select_can_cancel`, `skip_meaning` CANCEL).
    pub skip_legal: bool,
    /// Per potion slot: some USE_POTION of it is legal (`potions.can_use_now`).
    pub potion_use: [bool; MAX_POTIONS],
    /// Per potion slot: its DISCARD_POTION is legal (`potions.can_discard`).
    pub potion_discard: [bool; MAX_POTIONS],
    /// The engine's decision kind at the current decision (`None` once the episode is over): the
    /// `options` table is the decision's own list ([`PublicView::for_each_option`]).
    pub kind: Option<EngineKind>,
    /// Option row `i`'s CHOOSE_OPTION is legal (`options.enabled`).
    pub option_enabled: [bool; OPTION_ROWS],
    /// Write the thieves' escrow, `monsters.stolen_gold` and `gold_at_risk` (schema 1.24; the
    /// config's `sts.gold_escrow`): off, both columns stay 0.
    pub gold_escrow: bool,
}

impl Default for EncodeExtra {
    fn default() -> Self {
        EncodeExtra {
            hp_lost_combat: 0,
            turn: 0,
            playable: [false; MAX_HAND],
            at_turn: false,
            selectable: [false; CARD_ROWS],
            skip_legal: false,
            potion_use: [false; MAX_POTIONS],
            potion_discard: [false; MAX_POTIONS],
            kind: None,
            option_enabled: [false; OPTION_ROWS],
            gold_escrow: false,
        }
    }
}

/// Saturating conversion into an `i16` column.
pub fn sat16(x: i32) -> i16 {
    x.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// The code of an engine enum in a schema enum column: Java ordinal + 1 (0 = none).
fn code(ordinal: usize) -> i16 {
    ordinal as i16 + 1
}

/// The public row of a card at `loc`/`pos` (with `count` 0 and no per-decision flags).
pub fn card_row(c: &CardPublic, loc: Loc, pos: i16) -> CardRow {
    let mut a = [0i16; CARD_COLS];
    a[cc::CARD_ID] = code(c.id.index());
    a[cc::LOC] = loc as i16;
    a[cc::POS] = pos;
    a[cc::UPGRADES] = sat16(c.upgrades);
    a[cc::COST] = sat16(c.cost);
    a[cc::COST_FOR_TURN] = sat16(c.cost_for_turn);
    a[cc::BASE_DAMAGE] = sat16(c.base_damage);
    a[cc::DAMAGE] = sat16(c.damage);
    a[cc::BASE_BLOCK] = sat16(c.base_block);
    a[cc::BLOCK] = sat16(c.block);
    a[cc::MAGIC] = sat16(c.magic);
    a[cc::MISC] = sat16(c.misc);
    let mut b = [0u8; CARD_B_COLS];
    b[cb::COST_MODIFIED] = c.cost_modified as u8;
    b[cb::COST_MODIFIED_FOR_TURN] = c.cost_modified_for_turn as u8;
    b[cb::FREE_TO_PLAY_ONCE] = c.free_to_play_once as u8;
    b[cb::ETHEREAL] = c.ethereal as u8;
    b[cb::EXHAUST] = c.exhaust as u8;
    b[cb::RETAIN] = c.retain as u8;
    b[cb::INNATE] = c.innate as u8;
    b[cb::BOTTLED] = c.bottled as u8;
    CardRow { a, b }
}

fn put_card(obs: &mut ObsRow<'_>, row: usize, r: &CardRow) {
    obs.cards[row * CARD_COLS..(row + 1) * CARD_COLS].copy_from_slice(&r.a);
    obs.cards_b[row * CARD_B_COLS..(row + 1) * CARD_B_COLS].copy_from_slice(&r.b);
}

/// Writes a pile as sorted groups from `*row` on; returns the groups that did not fit.
fn pile_groups(
    obs: &mut ObsRow<'_>,
    row: &mut usize,
    pile: PileView<'_>,
    loc: Loc,
    keys: &mut Vec<CardRow>,
) -> i32 {
    pile.sorted_keys(keys, |c| card_row(c, loc, -1));
    let mut dropped = 0;
    let mut i = 0;
    while i < keys.len() {
        let mut j = i + 1;
        while j < keys.len() && keys[j] == keys[i] {
            j += 1;
        }
        if *row < CARD_ROWS {
            let mut r = keys[i];
            r.a[cc::COUNT] = sat16((j - i) as i32);
            put_card(obs, *row, &r);
            *row += 1;
        } else {
            dropped += 1;
        }
        i = j;
    }
    dropped
}

/// `E_SKIP_MEANING` codes.
const SKIP_MEANING_SKIP: i32 = 1;
const SKIP_MEANING_LEAVE: i32 = 3;
const SKIP_MEANING_CANCEL: i32 = 4;

/// What SKIP means at a decision of `kind` with no select screen up (schema 1.8): the skip
/// button of the boss relic screen, the overlay cancel of a labelled reward screen, the shop's
/// leave; 0 where the kind has no SKIP.
fn skip_meaning_of(kind: Option<EngineKind>) -> i32 {
    match kind {
        Some(EngineKind::BossRelic) => SKIP_MEANING_SKIP,
        Some(EngineKind::CombatReward) => SKIP_MEANING_CANCEL,
        Some(EngineKind::Shop) => SKIP_MEANING_LEAVE,
        _ => 0,
    }
}

/// Writes one `options` row.
fn put_option(obs: &mut ObsRow<'_>, row: usize, o: &OptionPublic, enabled: bool) {
    let x = &mut obs.options[row * OPTION_COLS..(row + 1) * OPTION_COLS];
    x[oc::KIND] = sat16(o.kind);
    x[oc::CONTENT_ID] = sat16(o.content_id);
    for (k, col) in [oc::P0, oc::P1, oc::P2, oc::P3, oc::P4, oc::P5, oc::P6]
        .into_iter()
        .enumerate()
    {
        x[col] = sat16(o.p[k]);
    }
    x[oc::ENABLED] = enabled as i16;
    x[oc::REF_ROW] = sat16(o.ref_row);
}

/// Writes one `relics` row.
fn put_relic_row(x: &mut [i16], r: &super::view::RelicPublic) {
    x[rc::RELIC_ID] = code(r.id.index());
    x[rc::COUNTER] = sat16(r.counter);
    x[rc::USED_UP] = r.used_up as i16;
    x[rc::GRAYSCALE] = r.grayscale as i16;
    x[rc::AUX0] = sat16(r.aux[0]);
    x[rc::AUX1] = sat16(r.aux[1]);
    // Schema 2.2: Orange Pellets' "still needed this turn" bits (`view::relic_need`).
    x[rc::NEED_ATTACK] = r.need[0] as i16;
    x[rc::NEED_SKILL] = r.need[1] as i16;
    x[rc::NEED_POWER] = r.need[2] as i16;
}

/// Writes every table of `obs` except `mask` and `hand_dmg` (the env writes those), zeroing
/// the rest; `scalars[decision_kind]` and `[schema_version]` are the env's too.
pub fn encode(
    v: &PublicView<'_>,
    extra: &EncodeExtra,
    s: &mut EncodeScratch,
    obs: &mut ObsRow<'_>,
) {
    // Zero first (writing only the blocks not zero already: the row is a reused block's).
    let mut lap = Lap::start();
    obs.zero_dirty();
    lap.mark(Sec::EncZero);
    let p = v.player();
    let in_combat = v.in_combat();
    let act = v.plays_on();
    let mut overflow = 0i32;

    // Monster rows first: the power table's owner codes refer to them. None out of combat (the
    // monster group between combats is the last fight's).
    let rows = if in_combat {
        v.monster_rows()
    } else {
        super::view::MonsterRows::default()
    };
    overflow += rows.overflow as i32;

    // ---- scalars ----------------------------------------------------------------------
    {
        let x = &mut *obs.scalars;
        x[sc::ACT] = v.act();
        x[sc::FLOOR] = v.floor();
        x[sc::HP] = p.hp;
        x[sc::MAX_HP] = p.max_hp;
        x[sc::ENERGY_MASTER] = p.energy_master;
        if in_combat {
            x[sc::BLOCK] = p.block;
            x[sc::ENERGY] = p.energy;
            x[sc::TURN] = extra.turn;
            x[sc::CARDS_PLAYED] = v.cards_played_this_turn();
            x[sc::ATTACKS_PLAYED] = v.attacks_played_this_turn();
            x[sc::HAND_SIZE] = v.hand_len() as i32;
            x[sc::DRAW_SIZE] = v.draw_pile().len() as i32;
            x[sc::DISCARD_SIZE] = v.discard_pile().len() as i32;
            x[sc::EXHAUST_SIZE] = v.exhaust_pile().len() as i32;
            x[sc::DAMAGE_TAKEN_COMBAT] = v.damage_received_this_combat();
            x[sc::HP_LOST_COMBAT] = extra.hp_lost_combat;
            x[sc::DISCARDED_THIS_TURN] = v.discarded_this_turn();
            // Schema 2.0: the stance and the counters the cards' texts print, at combat
            // decisions (0 at every other decision, the reward screen after the fight included).
            x[sc::STANCE] = stance_code(v.stance());
            x[sc::LAST_CARD_TYPE] = v.last_card_type().map_or(0, |t| code(t as usize) as i32);
            x[sc::MANTRA_GAINED] = v.mantra_gained();
            x[sc::FROST_CHANNELED] = v.frost_channeled();
            x[sc::LIGHTNING_CHANNELED] = v.lightning_channeled();
        }
        // Schema 2.0: the class the episode plays, at every decision of every episode kind.
        x[sc::CHARACTER] = player_class_code(v.player_class());
        x[sc::FROZEN_EYE] = v.has_relic(RelicId::FrozenEye) as i32;
        // Dome held and hiding the intents (0 under the research-only `sts.dome_intents_shown`).
        x[sc::RUNIC_DOME] = v.dome_hides_intents() as i32;
        x[sc::GOLD] = p.gold;
        x[sc::DECK_SIZE] = v.deck_size();
        x[sc::POTION_SLOTS] = p.potion_slots;
        x[sc::ROOM_KIND] = v.room_symbol();
        x[sc::ASCENSION] = v.ascension();
        // The run's history-determined counters (schema 1.11), in act and combat episodes alike.
        let [monster, shop, treasure] = v.event_chances_per_mille();
        x[sc::EVENT_CHANCE_MONSTER] = monster;
        x[sc::EVENT_CHANCE_SHOP] = shop;
        x[sc::EVENT_CHANCE_TREASURE] = treasure;
        x[sc::CARD_BLIZZ_RANDOMIZER] = v.card_blizz_randomizer();
        x[sc::BLIZZARD_POTION_MOD] = v.blizzard_potion_mod();
        // The final act (schema 1.16), in every episode kind: its availability and the keys
        // (0 with the flag off), and the facing while Surrounded (an Act-4 fight's).
        let f = v.final_act();
        x[sc::FINAL_ACT] = f.available as i32;
        x[sc::RUBY_KEY] = f.ruby as i32;
        x[sc::EMERALD_KEY] = f.emerald as i32;
        x[sc::SAPPHIRE_KEY] = f.sapphire as i32;
        x[sc::FACING_LEFT] = v.facing_left() as i32;
        if act {
            // The run's meta scalars (schema 1.8): the act's boss (the map's boss icon), the
            // shop's purge price, the event on screen and its page.
            x[sc::ACT_BOSS_ID] = v.act_boss().map_or(0, |e| e.index() as i32 + 1);
            x[sc::PURGE_COST] = v.purge_cost();
            x[sc::EVENT_ID] = v.event_id();
            x[sc::EVENT_SCREEN] = v.event_screen();
        }
        if let Some(sel) = v.select() {
            let (kind, id) = match sel.source {
                SelectSource::None => (SelectSourceKind::None, 0),
                SelectSource::Card(c) => (SelectSourceKind::Card, c.index() as i32 + 1),
                SelectSource::Relic(r) => (SelectSourceKind::Relic, r.index() as i32 + 1),
                SelectSource::Potion(p) => (SelectSourceKind::Potion, p.index() as i32 + 1),
                // A power's hook (schema 2.0): the power id + 1.
                SelectSource::Power(p) => (SelectSourceKind::Power, p.index() as i32 + 1),
                // The out-of-combat openers (schema 1.8): the option's class ordinal + 1 for a
                // campfire, the event id + 1 for an event and for Neow.
                SelectSource::Campfire(o) => (SelectSourceKind::Campfire, campfire_code(o)),
                SelectSource::Event(e) => (SelectSourceKind::Event, e.index() as i32 + 1),
                SelectSource::Shop => (SelectSourceKind::Shop, 0),
                SelectSource::Neow => (SelectSourceKind::Neow, EventId::Neow.index() as i32 + 1),
            };
            x[sc::SEL_SOURCE_KIND] = kind as i32;
            x[sc::SEL_SOURCE_ID] = id;
            x[sc::SEL_PURPOSE] = sel.purpose as i32;
            x[sc::SEL_MIN] = sel.min;
            x[sc::SEL_MAX] = sel.max;
            x[sc::SEL_PICKED] = sel.picked;
            x[sc::SEL_ANY_NUMBER] = sel.any_number as i32;
            x[sc::SEL_CAN_CANCEL] = extra.skip_legal as i32;
            x[sc::SEL_CAN_PICK_ZERO] = sel.can_pick_zero as i32;
            // E_SKIP_MEANING: SKIP is a card choice's or card reward's skip button (SKIP), at a
            // hand, grid or deck select the overlay's cancel button (CANCEL; never legal in
            // combat).
            x[sc::SKIP_MEANING] = match (extra.skip_legal, sel.screen) {
                (false, _) => 0,
                (true, SelectScreen::Choice | SelectScreen::Reward) => SKIP_MEANING_SKIP,
                (true, SelectScreen::Hand | SelectScreen::Grid | SelectScreen::Deck) => {
                    SKIP_MEANING_CANCEL
                }
            };
        } else if act && extra.skip_legal {
            x[sc::SKIP_MEANING] = skip_meaning_of(extra.kind);
        }
    }

    lap.mark(Sec::EncScalars);
    // ---- cards ------------------------------------------------------------------------
    let mut row = MAX_HAND;
    let draw_tables = !obs.next_hand.is_empty();
    if in_combat {
        // The draw odds and the next turn's sampled hands (schema 1.21): fed the hand, the known
        // draw-pile cards and the piles' sorted keys below, written after the card rows.
        if draw_tables {
            s.draw
                .begin(v.next_draw(), p.energy_master, v.draw_pile().len());
        }
        // The hand is kept at the turn's end under Runic Pyramid or the Equilibrium power (the
        // Defect's; J:actions/common/DiscardAtEndOfTurnAction.java:33 tests both).
        let pyramid = draw_tables
            && (v.has_relic(RelicId::RunicPyramid) || v.has_power(PowerId::Equilibrium));
        for (h, c) in v.hand().enumerate() {
            let mut r = card_row(&c, Loc::Hand, h as i16);
            if draw_tables {
                s.draw.hand(&r, pyramid);
            }
            if h >= MAX_HAND {
                overflow += 1;
                continue;
            }
            r.a[cc::COUNT] = 1;
            let playable = extra.at_turn && extra.playable[h];
            r.b[cb::PLAYABLE_NOW] = playable as u8;
            r.b[cb::ELIGIBLE] = (playable || extra.selectable[h]) as u8;
            put_card(obs, h, &r);
        }
    }
    // 1. The grid's groups: the rows its SELECT_CARD actions address (a combat pile's grid, or
    // a deck grid out of combat).
    if let Some(grid) = v.grid() {
        grid_keys(&grid, &mut s.grid);
        let keys = &s.grid;
        let mut i = 0;
        while i < keys.len() {
            let mut j = i + 1;
            while j < keys.len() && keys[j].0 == keys[i].0 {
                j += 1;
            }
            if row < CARD_ROWS {
                let mut r = keys[i].0;
                r.a[cc::COUNT] = sat16((j - i) as i32);
                r.b[cb::ELIGIBLE] = extra.selectable[row] as u8;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
            i = j;
        }
    }
    // 1b. A card choice's (or, out of combat, a card reward's) cards: the rows its SELECT_CARD
    // actions address, in screen order.
    let offer = if in_combat {
        Loc::OfferChoice
    } else {
        Loc::OfferReward
    };
    let reward_item = v.reward_item().map_or(-1, |k| k as i16);
    for (i, c) in v.choices().enumerate() {
        if row < CARD_ROWS {
            let mut r = card_row(&c, offer, sat16(i as i32));
            r.a[cc::COUNT] = 1;
            if !in_combat {
                r.a[cc::GROUP] = reward_item;
            }
            r.b[cb::ELIGIBLE] = extra.selectable[row] as u8;
            put_card(obs, row, &r);
            row += 1;
        } else {
            overflow += 1;
        }
    }
    if in_combat {
        // 2. A hand select's picks, then the cards the select's action holds out of their pile.
        for (k, c) in v.hand_selected().enumerate() {
            if row < CARD_ROWS {
                let mut r = card_row(&c, Loc::Selected, sat16(k as i32));
                r.a[cc::COUNT] = 1;
                r.b[cb::SELECTED] = 1;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
        }
        v.for_each_set_aside(|c| {
            if row < CARD_ROWS {
                let mut r = card_row(&c, Loc::SetAside, -1);
                r.a[cc::COUNT] = 1;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
        });
        // 3. Cards in play.
        for c in v.in_play() {
            if row < CARD_ROWS {
                let mut r = card_row(&c, Loc::Limbo, -1);
                r.a[cc::COUNT] = 1;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
        }
        // 4. Draw-pile cards at a public position, top first.
        let draw_rows = row;
        let draw = &mut s.draw;
        v.for_each_known_draw(|c, pos| {
            let mut r = card_row(&c, Loc::Draw, sat16(pos as i32));
            if draw_tables {
                draw.known(&r, pos);
            }
            if row < CARD_ROWS {
                r.a[cc::COUNT] = 1;
                r.b[cb::POS_KNOWN] = 1;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
        });
        let pile = v.draw_pile();
        overflow += pile_groups(obs, &mut row, pile, Loc::Draw, &mut s.keys);
        let draw_rows = draw_rows..row;
        if draw_tables {
            s.draw.unknown_from(&s.keys);
        }
        overflow += pile_groups(obs, &mut row, v.discard_pile(), Loc::Discard, &mut s.keys);
        if draw_tables {
            s.draw.discard_from(&s.keys);
        }
        overflow += pile_groups(obs, &mut row, v.exhaust_pile(), Loc::Exhaust, &mut s.keys);
        // The odds on the draw-pile rows just written, and `next_hand` (schema 1.21).
        if draw_tables {
            s.draw.write(obs, pile.len(), draw_rows);
        }
    } else {
        // 1c. The shop screen's card slots (SHOP): the rows its SELECT_CARD actions address, in
        // the oracle's slot order, with their prices.
        v.for_each_shop_card(|c, slot, price| {
            if row < CARD_ROWS {
                let mut r = card_row(&c, Loc::OfferShop, sat16(slot as i32));
                r.a[cc::COUNT] = 1;
                r.a[cc::PRICE] = sat16(price);
                r.b[cb::ELIGIBLE] = extra.selectable[row] as u8;
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
        });
        // 2. The reward screen's card items' cards (COMBAT_REWARD): public by decision.
        let mut k_prev = usize::MAX;
        let mut pos = 0i32;
        v.for_each_reward_card(|c, k| {
            if k != k_prev {
                k_prev = k;
                pos = 0;
            }
            if row < CARD_ROWS {
                let mut r = card_row(&c, Loc::OfferReward, sat16(pos));
                r.a[cc::COUNT] = 1;
                r.a[cc::GROUP] = sat16(k as i32);
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
            pos += 1;
        });
        // 3. The master deck as groups.
        let deck = v.deck();
        deck.sorted_keys(&mut s.keys, |c| card_row(c, Loc::Deck, -1));
        let keys = &s.keys;
        let mut i = 0;
        while i < keys.len() {
            let mut j = i + 1;
            while j < keys.len() && keys[j] == keys[i] {
                j += 1;
            }
            if row < CARD_ROWS {
                let mut r = keys[i];
                r.a[cc::COUNT] = sat16((j - i) as i32);
                put_card(obs, row, &r);
                row += 1;
            } else {
                overflow += 1;
            }
            i = j;
        }
    }

    lap.mark(Sec::EncCards);
    // ---- monsters and powers (in combat) ----------------------------------------------
    if in_combat {
        let mut prow = 0usize;
        let mut put_power = |obs: &mut ObsRow<'_>, owner: i16, pw: super::view::PowerPublic| {
            if prow >= POWER_ROWS {
                return false;
            }
            let x = &mut obs.powers[prow * POWER_COLS..(prow + 1) * POWER_COLS];
            x[pc::OWNER] = owner;
            x[pc::POWER_ID] = code(pw.id.index());
            x[pc::AMOUNT] = sat16(pw.amount);
            x[pc::AMOUNT2] = sat16(pw.amount2);
            x[pc::JUST_APPLIED] = pw.just_applied as i16;
            x[pc::POWER_TYPE] = code(pw.power_type.index());
            if let Some(h) = pw.card {
                x[pc::CARD_ID] = code(h.id.index());
                x[pc::CARD_UPGRADES] = sat16(h.upgrades);
                // Schema 2.3: the held card's raw cost and free flag, as a card row shows them.
                x[pc::CARD_COST] = sat16(h.cost);
                x[pc::CARD_FREE_TO_PLAY_ONCE] = h.free_to_play_once as i16;
            }
            prow += 1;
            true
        };
        for pw in v.powers(None) {
            if !put_power(obs, 0, pw) {
                overflow += 1;
            }
        }
        for r in 0..rows.n {
            let k = rows.idx[r];
            let m = v.monster(k);
            let x = &mut obs.monsters[r * MONSTER_COLS..(r + 1) * MONSTER_COLS];
            x[mc::MONSTER_ID] = code(m.id.index());
            x[mc::SPAWN] = sat16(m.spawn);
            x[mc::LIST_POS] = sat16(m.list_pos);
            x[mc::HP] = sat16(m.hp);
            x[mc::MAX_HP] = sat16(m.max_hp);
            x[mc::BLOCK] = sat16(m.block);
            // An intent the UI does not draw is HIDDEN, not the Java intent UNKNOWN (schema 1.4).
            x[mc::INTENT] = m.intent.intent.map_or(INTENT_HIDDEN, |i| code(i.index()));
            x[mc::INTENT_DMG] = sat16(m.intent.dmg);
            x[mc::INTENT_HITS] = sat16(m.intent.hits);
            x[mc::HALF_DEAD] = m.half_dead as i16;
            x[mc::DYING] = m.dying as i16;
            x[mc::ESCAPING] = m.escaping as i16;
            x[mc::MINION] = m.minion as i16;
            x[mc::CARD_TARGETABLE] = m.card_targetable as i16;
            x[mc::POTION_TARGETABLE] = m.potion_targetable as i16;
            for (i, col) in [mc::MOVE1, mc::MOVE2, mc::MOVE3].into_iter().enumerate() {
                x[col] = m.last_moves[i].map_or(0, |mv| mv.0 as i16 + 1);
            }
            x[mc::TURNS_TAKEN] = sat16(m.turns_taken);
            x[mc::AUX0] = sat16(m.aux[0]);
            x[mc::AUX1] = sat16(m.aux[1]);
            if extra.gold_escrow {
                // Schema 1.24, behind `sts.gold_escrow`: a thief's escrow, and it again while its
                // escape is next (`view::monster_escrow`).
                x[mc::STOLEN_GOLD] = sat16(m.stolen_gold);
                x[mc::GOLD_AT_RISK] = sat16(m.gold_at_risk);
            }
            for pw in v.powers(Some(k)) {
                if !put_power(obs, 1 + r as i16, pw) {
                    overflow += 1;
                }
            }
        }
    }

    // ---- orbs (in combat; schema 2.0) --------------------------------------------------
    if in_combat {
        for (r, o) in v.orbs().enumerate() {
            if r >= ORB_ROWS {
                overflow += 1;
                continue;
            }
            let x = &mut obs.orbs[r * ORB_COLS..(r + 1) * ORB_COLS];
            x[ob::ORB_ID] = code(o.id.index());
            x[ob::PASSIVE] = sat16(o.passive);
            x[ob::EVOKE] = sat16(o.evoke);
        }
    }

    lap.mark(Sec::EncMonsters);
    // ---- potions ----------------------------------------------------------------------
    for (s_, pot) in v.potions().enumerate() {
        if s_ >= MAX_POTIONS {
            overflow += 1;
            continue;
        }
        let x = &mut obs.potions[s_ * POTION_COLS..(s_ + 1) * POTION_COLS];
        x[po::SLOT_EXISTS] = 1;
        if let Some(id) = pot.id {
            x[po::POTION_ID] = code(id.index());
            x[po::CAN_USE_NOW] = extra.potion_use[s_] as i16;
            x[po::TARGET_REQUIRED] = id.def().target_required as i16;
            x[po::CAN_DISCARD] = extra.potion_discard[s_] as i16;
            x[po::POTENCY] = sat16(pot.potency);
        }
    }

    // ---- relics -----------------------------------------------------------------------
    for (i, r) in v.relics().enumerate() {
        if i >= RELIC_ROWS {
            overflow += 1;
            continue;
        }
        put_relic_row(&mut obs.relics[i * RELIC_COLS..(i + 1) * RELIC_COLS], &r);
    }

    lap.mark(Sec::EncItems);
    // ---- options and map (the act episodes, schema 1.8) --------------------------------
    if act {
        if let Some(kind) = extra.kind {
            let mut i = 0usize;
            v.for_each_option(kind, &mut s.opts, |o| {
                if i < OPTION_ROWS {
                    put_option(obs, i, &o, extra.option_enabled[i]);
                } else {
                    overflow += 1;
                }
                i += 1;
            });
        }
        lap.mark(Sec::EncOptions);
        // The grid's part from a cached entry of the grid (the same table as
        // `PublicView::for_each_map_node`'s calls written into the zeroed table): a search-pool
        // slot's through the worker thread's cache ([`super::view::MapCache`]), an env's through
        // its own entry ([`super::view::EnvMap`]).
        if s.thread_paths {
            super::view::write_map_table_per_thread(v, obs.map);
        } else {
            v.write_map_table_env(&mut s.map, obs.map);
        }
        lap.mark(Sec::EncMap);
        // The map paths (schema 1.19): the current node (the root before the act's first map
        // click, schema 1.26) and each MAP option's destination, from the rows just written
        // ([`super::paths`]).
        let at = match v.current_map_row() {
            Some(r) => Standing::Node(r),
            None if v.at_map_root() => Standing::Root,
            None => Standing::Nowhere,
        };
        overflow += if s.thread_paths {
            super::paths::write_per_thread(obs, at)
        } else {
            super::paths::write(obs, at, s.paths.get_or_insert_with(Box::default))
        };
        lap.mark(Sec::EncPaths);
        // The next-room bags (schema 1.19): `(bag, id, p)` rows, grouped by bag.
        let bags = v.next_room_bags(&mut s.bags);
        for (k, r) in bags.rows().iter().enumerate() {
            let x = &mut obs.bags[k * BAG_COLS..(k + 1) * BAG_COLS];
            x[bg::BAG] = r.bag as i16;
            x[bg::ID] = r.id;
            x[bg::P] = r.p;
        }
        overflow += bags.overflow as i32;
        lap.mark(Sec::EncBags);
        // The act-deck table (schema 1.22): at v1's decisions (CARD_REWARD, SHOP, DECK_SELECT,
        // BOSS_RELIC), from the rows just written ([`super::act_deck`]).
        if let Some(kind) = extra.kind.filter(|&k| super::act_deck::writes_at(k))
            && !in_combat
        {
            let legal = super::act_deck::Legal {
                selectable: &extra.selectable,
                option_enabled: &extra.option_enabled,
            };
            overflow += super::act_deck::write(v, kind, &mut s.act_deck, obs, legal);
        }
        lap.mark(Sec::EncActDeck);
    }
    obs.scalars[sc::OBS_OVERFLOW] = overflow;
    debug_assert!(rows.n <= MAX_MONSTERS);
}

/// A campfire option's code (`select_source_id` of a Smith or Toke grid; the `E_camp` codes of
/// `spec_data.OPTION_ENUMS`: REST 1, SMITH 2, LIFT 3, TOKE 4, DIG 5, RECALL 6): the CAMPFIRE
/// option's code table, written out in `view::campfire_option_code` (frozen in v1.2).
pub fn campfire_code(o: CampfireOptionKind) -> i32 {
    super::view::campfire_option_code(o)
}
