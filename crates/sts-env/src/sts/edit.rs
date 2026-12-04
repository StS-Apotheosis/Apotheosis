//! State edits of a live run's game, out of combat: the deck, the potions and the max HP
//! (`EnvEpisode`'s edit methods, crates/sts-py/src/env_episode.rs; the perturbed pre-Heart states
//! of `sts_train.heart_perturb`; a replayed world's `edits`, [`super::replay`]), the doors'
//! edits (tools/doors/: [`set_hp`], [`obtain_potion`], [`clear_potions`], [`set_next_monsters`])
//! and the act's boss ([`set_act_boss`]: one deck against each of an act's bosses from one state).
//! Each edit goes through the game's own path where Java has one, so the state is one the game
//! reaches by the same event at that decision:
//!
//! - [`add_card`] is a card reward's pick (`CardRewardScreen.acquireCard`): the card made as
//!   `CardLibrary.getCopy(id, upgrades, 0)` makes it, then the `FastCardObtainEffect`'s
//!   constructor (Omamori negates a curse) and completion (every relic's `onObtainCard`: the eggs'
//!   upgrade, Ceramic Fish's gold, Darkstone Periapt's max HP; the master deck; every relic's
//!   `onMasterDeckChange`), run at once instead of at the effects stage's next visit;
//! - [`remove_card`] is `masterDeck.removeCard` (Parasite's max HP, `onMasterDeckChange`, a bottled
//!   card kept by its relic as the purges keep it);
//! - [`upgrade_card`] is the campfire smith's `c.upgrade()` on a card whose `canUpgrade()` holds;
//! - [`remove_potion`] and [`clear_potions`] are `AbstractPlayer.removePotion` (on one slot, on
//!   each);
//! - [`obtain_potion`] is `AbstractPlayer.obtainPotion` (Sozu, its callers' check, is not
//!   consulted).
//!
//! Five are **synthetic** (no Java counterpart): [`downgrade_card`] replaces a card by a fresh
//! copy one upgrade lower, [`set_max_hp`] sets the max HP with no hook (the current HP clamped to
//! it), [`set_hp`] sets the current HP with no hook, [`set_next_monsters`] rewrites the hidden
//! front of the act's monster list, and [`set_act_boss`] makes another of the act's bosses the
//! act's boss (`bossKey` and `bossList`'s head together, before the boss room). A synthetic edit
//! reaches states the game reaches only by other routes (a card never upgraded; a max HP or an HP
//! from other events; any fight sequence; another seed's boss), which is what a perturbation
//! wants.
//!
//! Every deck and HP edit refuses a combat ([`EditError::InCombat`]): the master deck reaches the
//! piles only at the next fight's start (`preBattlePrep`), and an HP change in combat would skip
//! the bloodied hooks (`onBloodied` / `onNotBloodied`: Red Skull's Strength), whose actions an
//! edit cannot run (the fight's start recomputes the flag). [`set_act_boss`] refuses a combat
//! and the act's boss room. The potion edits and [`set_next_monsters`] apply anywhere. The deck
//! edits also refuse an open grid ([`EditError::GridOpen`]: a DECK_SELECT decision, the shop's
//! purge, a relic's or an event's grid), whose rows and picks are master-deck indices that a
//! removal would shift and an addition would leave out. The edits read no RNG stream, so a
//! determinization after them (`EnvSlot::determinize`) builds the next fight's draw pile from the
//! edited deck. The caller re-reads the decision afterwards (the mask and the observation:
//! `EnvSlot::refresh_decision`, or `EnvSlot::settle_decision` where the env's auto chain may act
//! on the edited state: a potion removed under `auto_claim_potions`).
//!
//! **Necronomicurse:** Java's `onRemoveFromMasterDeck` obtains a copy back
//! (J:cards/curses/Necronomicurse.java:36); the engine has not ported that override (Parasite's is
//! the one ported), so [`remove_card`] on it removes it for good, a state the game never reaches.
//! The perturbation never removes it (`sts_train.heart_perturb`'s candidates leave it out).
//!
//! [`pools`] lists the content the perturbation draws from: the Ironclad card pools by rarity
//! (`AbstractDungeon.common/uncommon/rareCardPool`), the curses `CardLibrary.getCurse` draws and
//! the potions `PotionHelper.getPotions(IRONCLAD)` holds, by rarity; [`pools_for`] another
//! class's.
//!
//! **The class** (the multi-character port's step S9): the doors that take an id ask the game's
//! own class (`Player::class`): [`add_card`] refuses another character's card
//! (`super::class_card`), [`obtain_potion_checked`] a potion outside the class's pool. A card of
//! a class the engine has not ported (a stub, held by a run of another class until it stops at
//! its next fight) is refused by [`upgrade_card`] and [`downgrade_card`], whose upgrade would
//! run its stub body.

use sts_engine::Game;
use sts_engine::cards::{IdGen, abstract_card, card_group};
use sts_engine::characters::abstract_player;
use sts_engine::dungeons::abstract_dungeon;
use sts_engine::generated::enums::{
    CardRarity, CurrentScreen, PlayerClass, PotionRarity, RoomPhase,
};
use sts_engine::generated::ids::{CardId, EncounterId, PotionId};
use sts_engine::generated::pools;
use sts_engine::helpers::card_library;
use sts_engine::vfx::{Effect, fast_card_obtain_effect};

/// Why an edit was refused (the game is left as it was).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// A deck or HP edit in combat (module docs).
    InCombat,
    /// A deck edit while a grid over the master deck is open (module docs).
    GridOpen,
    /// An index past the deck's or the potion belt's end.
    Index(String),
    /// Anything else: an unknown or unported id, a card that cannot take the upgrade.
    Refused(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::InCombat => write!(
                f,
                "in combat: deck and HP edits apply out of combat only (the master deck reaches \
                 the piles at the next fight's start; an HP change would skip the bloodied hooks: \
                 set HP before the fight)"
            ),
            EditError::GridOpen => write!(
                f,
                "a grid is open (its rows are master-deck indices): deck edits apply at other \
                 decisions only"
            ),
            EditError::Index(m) | EditError::Refused(m) => write!(f, "{m}"),
        }
    }
}

fn out_of_combat(g: &Game) -> Result<(), EditError> {
    if g.room.phase == RoomPhase::Combat {
        Err(EditError::InCombat)
    } else {
        Ok(())
    }
}

/// A deck edit's guard: out of combat, no grid open over the master deck (module docs).
fn deck_editable(g: &Game) -> Result<(), EditError> {
    out_of_combat(g)?;
    if (g.ui.is_screen_up && g.ui.screen == CurrentScreen::Grid)
        || !g.ui.grid.deck_selected.is_empty()
    {
        Err(EditError::GridOpen)
    } else {
        Ok(())
    }
}

fn deck_index(g: &Game, index: usize) -> Result<(), EditError> {
    if index < g.player.master_deck.len() {
        Ok(())
    } else {
        Err(EditError::Index(format!(
            "deck index {index} past the deck's end ({} cards)",
            g.player.master_deck.len()
        )))
    }
}

/// One master-deck card as [`deck`] reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeckEntry {
    pub id: CardId,
    /// `timesUpgraded` (Searing Blow's can pass 1).
    pub upgrades: i32,
    pub misc: i32,
    /// `canUpgrade()`: [`upgrade_card`] takes it.
    pub can_upgrade: bool,
    /// `getPurgeableCards()`'s test: not Necronomicurse, Curse of the Bell or Ascender's Bane.
    pub purgeable: bool,
    /// In a bottle (Bottled Flame, Lightning or Tornado).
    pub bottled: bool,
}

/// The master deck in order (the index the edits take).
pub fn deck(g: &Game) -> Vec<DeckEntry> {
    g.player
        .master_deck
        .iter()
        .map(|c| DeckEntry {
            id: c.id,
            upgrades: c.times_upgraded,
            misc: c.misc,
            can_upgrade: abstract_card::can_upgrade(c),
            purgeable: card_group::is_purgeable(c),
            bottled: c.in_bottle_flame || c.in_bottle_lightning || c.in_bottle_tornado,
        })
        .collect()
}

/// Obtains card `id` upgraded `upgrades` times as a card reward's pick obtains it (module docs):
/// `Ok(true)` when it joined the master deck, `Ok(false)` when Omamori negated it (a curse; a
/// charge spent, as the game spends it). Each upgrade must be one `canUpgrade()` allows (twice:
/// Searing Blow alone). Refuses an unported card, another character's than the game's class
/// (`super::class_card`), a combat and an open grid; a refusal leaves the
/// game as it was, its object ids included (the upgrades are checked on a scratch copy first).
pub fn add_card(g: &mut Game, id: CardId, upgrades: i32) -> Result<bool, EditError> {
    deck_editable(g)?;
    if !abstract_card::is_implemented(id) {
        return Err(EditError::Refused(format!(
            "{} is not ported",
            id.java_id()
        )));
    }
    if !super::class_card(g.player.class, id) {
        return Err(EditError::Refused(format!(
            "{} is another character's",
            id.java_id()
        )));
    }
    let mut probe = card_library::get_copy(&g.player, id, 0, 0, &mut IdGen::default());
    for k in 0..upgrades.max(0) {
        if !abstract_card::can_upgrade(&probe) {
            return Err(EditError::Refused(format!(
                "{} cannot take upgrade {} (canUpgrade() is false)",
                id.java_id(),
                k + 1
            )));
        }
        abstract_card::upgrade(&mut probe);
    }
    let card = card_library::get_copy(&g.player, id, upgrades.max(0), 0, &mut g.ids);
    let c = g.cards.push(card);
    match fast_card_obtain_effect::new(g, c) {
        Effect::FastCardObtain { card, done: false } => {
            fast_card_obtain_effect::complete(g, card);
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Removes the master deck's card at `index` (`masterDeck.removeCard`, module docs); returns its
/// id. Any card, unpurgeable and bottled ones included (the caller's choice; Necronomicurse comes
/// back in Java, not here: module docs).
pub fn remove_card(g: &mut Game, index: usize) -> Result<CardId, EditError> {
    deck_editable(g)?;
    deck_index(g, index)?;
    let id = g.player.master_deck[index].id;
    card_group::remove_from_master_deck(g, index);
    Ok(id)
}

/// Upgrades the master deck's card at `index` once (the smith's `c.upgrade()`); refused where
/// `canUpgrade()` is false (a curse, a status, an upgraded card but Searing Blow).
pub fn upgrade_card(g: &mut Game, index: usize) -> Result<(), EditError> {
    deck_editable(g)?;
    deck_index(g, index)?;
    stub_refused(g, index)?;
    let c = &mut g.player.master_deck[index];
    if !abstract_card::can_upgrade(c) {
        return Err(EditError::Refused(format!(
            "{} at {index} cannot be upgraded",
            c.id.java_id()
        )));
    }
    abstract_card::upgrade(c);
    Ok(())
}

/// Synthetic (module docs): the master deck's card at `index` becomes a fresh copy of its card
/// one upgrade lower (`CardLibrary.getCopy(id, timesUpgraded - 1, misc)`), keeping the old
/// object's identity (`uid`, `uuid`: a bottle's relic still holds it) and bottle marks. Refused
/// on a card never upgraded.
pub fn downgrade_card(g: &mut Game, index: usize) -> Result<(), EditError> {
    deck_editable(g)?;
    deck_index(g, index)?;
    stub_refused(g, index)?;
    let old = &g.player.master_deck[index];
    if old.times_upgraded <= 0 {
        return Err(EditError::Refused(format!(
            "{} at {index} is not upgraded",
            old.id.java_id()
        )));
    }
    // A scratch id generator: the copy takes the old object's identity, so the game's own ids
    // do not move.
    let mut c = card_library::get_copy(
        &g.player,
        old.id,
        old.times_upgraded - 1,
        old.misc,
        &mut IdGen::default(),
    );
    c.uid = old.uid;
    c.uuid = old.uuid;
    c.in_bottle_flame = old.in_bottle_flame;
    c.in_bottle_lightning = old.in_bottle_lightning;
    c.in_bottle_tornado = old.in_bottle_tornado;
    g.player.master_deck[index] = c;
    Ok(())
}

/// Empties potion slot `slot` (`removePotion`); returns the potion it held (`None`: the slot was
/// empty). In combat too, as `EnvEpisode.clear_potions`.
pub fn remove_potion(g: &mut Game, slot: usize) -> Result<Option<PotionId>, EditError> {
    let held = g
        .player
        .potions
        .get(slot)
        .ok_or_else(|| {
            EditError::Index(format!(
                "potion slot {slot} past the belt's end ({} slots)",
                g.player.potions.len()
            ))
        })?
        .as_ref()
        .map(|p| p.id);
    abstract_player::remove_potion(g, slot);
    Ok(held)
}

/// Empties every potion slot (`removePotion` on each: the slot becomes a `PotionSlot`). In
/// combat too.
pub fn clear_potions(g: &mut Game) {
    for slot in 0..g.player.potions.len() {
        abstract_player::remove_potion(g, slot);
    }
}

/// Obtains potion `id` into the first empty slot, as `AbstractPlayer.obtainPotion` does (Sozu is
/// its callers' check and is not consulted); `false`, the game unchanged, with every slot full.
/// In combat too.
pub fn obtain_potion(g: &mut Game, id: PotionId) -> bool {
    abstract_player::obtain_potion(g, sts_engine::potions::new(id))
}

/// [`obtain_potion`] behind the config's door, in its order: refuses an unported potion
/// (`potions::is_implemented`: a stub of the class's own pool would truncate the episode when
/// used), then a potion outside the game's class's pool (`super::class_potion`), with the
/// config's messages; as the Python `obtain_potion` and the replay's `obtain_potion` op do.
pub fn obtain_potion_checked(g: &mut Game, id: PotionId) -> Result<bool, EditError> {
    let class = g.player.class;
    if !sts_engine::potions::is_implemented(id) {
        return Err(EditError::Refused(format!(
            "potion {:?} is not ported",
            id.java_id()
        )));
    }
    if !super::class_potion(class, id) {
        return Err(EditError::Refused(format!(
            "potion {:?} is not in the {}'s pool",
            id.java_id(),
            super::character_title(class)
        )));
    }
    Ok(obtain_potion(g, id))
}

/// Refuses a deck card of a class the engine has not ported (module docs "The class"): its
/// upgrade would run the stub's body. Every card an Ironclad run holds is ported.
fn stub_refused(g: &Game, index: usize) -> Result<(), EditError> {
    let id = g.player.master_deck[index].id;
    if abstract_card::is_implemented(id) {
        Ok(())
    } else {
        Err(EditError::Refused(format!(
            "{} at {index} is not ported",
            id.java_id()
        )))
    }
}

/// Synthetic (module docs): the current HP becomes `hp`, clamped to `1..=max HP`; no hook runs.
/// Out of combat only (the bloodied hooks, module docs).
pub fn set_hp(g: &mut Game, hp: i32) -> Result<(), EditError> {
    out_of_combat(g)?;
    g.player.c.hp = hp.clamp(1, g.player.c.max_hp.max(1));
    Ok(())
}

/// Synthetic (module docs): the max HP becomes `max_hp` (at least 1), the current HP clamped to
/// it; no relic or power hook runs.
pub fn set_max_hp(g: &mut Game, max_hp: i32) -> Result<(), EditError> {
    out_of_combat(g)?;
    let p = &mut g.player.c;
    p.max_hp = max_hp.max(1);
    p.hp = p.hp.min(p.max_hp);
    Ok(())
}

/// Synthetic (module docs): sets the next hallway fights. The hidden front of the act's monster
/// list (`monsterList`, which every MONSTER room, and every `?` room that rolls a fight, pops
/// from) becomes `ids`, replacing as many entries as given and appending past the list's end.
/// Inside a hallway room (its fight, its rewards, a `?` that rolled a fight) the list's head is
/// the current fight, public and popped on the room's exit: the hidden part, and so the next
/// fights, start after it. Any encounter is accepted (an elite's, a boss's, another act's). An
/// edit of hidden state, meant after a determinization (which regenerates the list).
pub fn set_next_monsters(g: &mut Game, ids: &[EncounterId]) {
    let start = usize::from(g.det.monster.head_live || g.det.monster.forced.is_some());
    for (i, &id) in ids.iter().enumerate() {
        let at = start + i;
        if at < g.monster_list.len() {
            g.monster_list[at] = id;
        } else {
            g.monster_list.push(id);
        }
    }
}

/// Synthetic (module docs): the act's boss becomes `id`, one of the act's bosses still in
/// `bossList` (the act's three less the content mask's, or TheEnding's Heart; `id` already the
/// boss: nothing moves). Everything that reads the boss then agrees: `bossKey`, set as `setBoss`
/// sets it (the map's boss icon, `PublicView::act_boss` and the observation's
/// `scalars.act_boss_id`, the encounter `getBoss` builds when the boss room is entered), and
/// `bossList`'s head (the entry that room removes): `id` swaps places with the old head, the
/// rest of the list as it was. No hook runs and no RNG stream is read: the bosses are read only
/// at the boss room.
///
/// Refused ([`EditError::Refused`] unless said otherwise) in combat ([`EditError::InCombat`]),
/// once the act's boss room has been entered (`DungeonMap.atBoss`, set by `getBoss`: from the
/// boss's fight through its rewards and chest to the next act), and for an encounter outside the
/// act's remaining bosses (another act's boss, an elite, a hallway fight).
///
/// **A20 Act 3's double boss:** the edit sets the first boss. The second (`goToDoubleBoss` reads
/// `bossList`'s head once the first room removed its own) stays hidden, another of the act's
/// bosses: the list's second entry as it was, unless that entry is `id`, whose place the old
/// first boss then takes. The edit is refused from the first boss room on, so the second cannot
/// be chosen.
///
/// **With the determinizer:** the boss is public, so a determinization keeps `bossKey` and
/// rebuilds `bossList` behind it: either order leaves `id` the boss, and in either the second
/// Act-3 boss at A20 is a uniform draw from the other two, as in an unedited world (edit first:
/// the determinizer draws the tail behind `bossKey`; determinize first: its tail is in uniform
/// order, so the swap's second entry is either of the other two with equal chance). In Acts 1-2
/// the list past its head is dead state (the next act builds its own): the two orders give
/// equivalent worlds.
///
/// A boss start's record (`det.boss.forced`, the head the determinizer puts back and
/// `determinize::validate` checks) follows the edit. A defence only: a boss start begins in its
/// boss room, whose `atBoss` refuses the edit first.
pub fn set_act_boss(g: &mut Game, id: EncounterId) -> Result<(), EditError> {
    out_of_combat(g)?;
    if g.map.at_boss {
        return Err(EditError::Refused(format!(
            "the act's boss room has been entered (act {}): the boss is set before it",
            g.act_num
        )));
    }
    let Some(p) = g.boss_list.iter().position(|&b| b == id) else {
        let names: Vec<&str> = g.boss_list.iter().map(|e| e.java_id()).collect();
        return Err(EditError::Refused(format!(
            "{} is not one of the act's bosses (act {}: {names:?})",
            id.java_id(),
            g.act_num
        )));
    };
    g.boss_list.swap(0, p);
    abstract_dungeon::set_boss(g, id);
    if g.det.boss.forced.is_some() {
        g.det.boss.forced = Some(id);
    }
    Ok(())
}

/// The content a perturbation draws from (module docs), each list in the game's order, ported
/// content only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pools {
    /// The class's card pools: common, uncommon, rare (no basic, status or curse card).
    pub cards: [Vec<CardId>; 3],
    /// `CardLibrary.getCurse()`'s draw: the curses less Ascender's Bane, Necronomicurse, Curse
    /// of the Bell and Pride (`card_library::get_curse`'s list).
    pub curses: Vec<CardId>,
    /// `PotionHelper.getPotions(class)` by rarity: common, uncommon, rare.
    pub potions: [Vec<PotionId>; 3],
}

/// [`Pools`] (module docs): the Ironclad's ([`pools_for`]).
pub fn pools() -> Pools {
    pools_for(PlayerClass::Ironclad)
}

/// [`Pools`] of `class`: its card pools (`ClassPools`' common, uncommon and rare: the generated
/// `pools::*_CARD_POOL` for the Ironclad), the curses (shared) and its potion pool by rarity.
pub fn pools_for(class: PlayerClass) -> Pools {
    let class_pools = class.pools();
    let ported = |list: &[CardId]| -> Vec<CardId> {
        list.iter()
            .copied()
            .filter(|&c| abstract_card::is_implemented(c))
            .collect()
    };
    let potions = |rarity: PotionRarity| -> Vec<PotionId> {
        class_pools
            .potion_pool
            .iter()
            .copied()
            .filter(|&p| p.def().rarity == rarity && sts_engine::potions::is_implemented(p))
            .collect()
    };
    let curses = pools::hash_order::CARD_LIBRARY_CURSES
        .iter()
        .copied()
        .filter(|&c| {
            !matches!(
                c,
                CardId::AscendersBane
                    | CardId::Necronomicurse
                    | CardId::CurseOfTheBell
                    | CardId::Pride
            ) && abstract_card::is_implemented(c)
        })
        .collect();
    let out = Pools {
        cards: [
            ported(class_pools.common_card_pool),
            ported(class_pools.uncommon_card_pool),
            ported(class_pools.rare_card_pool),
        ],
        curses,
        potions: [
            potions(PotionRarity::Common),
            potions(PotionRarity::Uncommon),
            potions(PotionRarity::Rare),
        ],
    };
    debug_assert!(
        out.cards
            .iter()
            .zip([CardRarity::Common, CardRarity::Uncommon, CardRarity::Rare])
            .all(|(l, r)| l.iter().all(|c| c.def().rarity == r))
    );
    out
}
