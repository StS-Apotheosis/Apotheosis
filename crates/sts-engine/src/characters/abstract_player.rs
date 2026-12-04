//! Java: com/megacrit/cardcrawl/characters/AbstractPlayer.java (+ core/EnergyManager.java for
//! `energy`, ui/panels/EnergyPanel.java for `EnergyPanel.totalCount`).

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::defect::evoke_orb_action::EvokeOrbAction;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef, abstract_card, card_group};
use crate::creature::{self, Creature, CreatureCore, has_power};
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType, PlayerClass, RoomPhase};
use crate::generated::ids::{CardId, PotionId, PowerId, RelicId, StanceId};
use crate::monsters::{MonRef, monster_group};
use crate::orbs::{self, Orb, OrbSlots};
use crate::potions::{self, Potion};
use crate::powers;
use crate::relics::{self, Relic};
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::screens::death_screen;
use crate::ui::{energy_panel, top_panel};
use crate::{rng, site};

/// `AbstractPlayer.stance` (:135, `new NeutralStance()`; never null): the stance's class. No
/// stance class has an instance field (J:stances/AbstractStance.java:17-26 is text, colour, image
/// and particle timers), so the id is the object. Stored as the id's index XOR Neutral's:
/// `StanceId::Neutral` is not index 0 of the generated enum (the ids are sorted), and this way
/// the default, and the all-zero value, is `NeutralStance`, the Ironclad's, with one byte and a
/// compare against zero on the paths every character runs.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerStance(u8);

impl PlayerStance {
    /// `new NeutralStance()`.
    pub const NEUTRAL: PlayerStance = PlayerStance::of(StanceId::Neutral);

    /// The stance of class `id`.
    pub const fn of(id: StanceId) -> PlayerStance {
        PlayerStance(id as u8 ^ StanceId::Neutral as u8)
    }

    /// The stance's class (`stance.ID`).
    pub const fn id(self) -> StanceId {
        match StanceId::from_index((self.0 ^ StanceId::Neutral as u8) as usize) {
            Some(id) => id,
            // Unreachable through `of`; a byte no stance has reads as Neutral.
            None => StanceId::Neutral,
        }
    }

    /// `stance.ID.equals("Neutral")`.
    pub const fn is_neutral(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Debug for PlayerStance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.id())
    }
}

/// The player: `AbstractCreature` fields plus `AbstractPlayer`'s logic fields.
#[derive(Debug, PartialEq)]
pub struct Player {
    pub c: CreatureCore,
    /// `chosenClass` (:110, set by the constructor, :184): the character. One byte (the generated
    /// enum). The Ironclad unless [`create_character`] or the spec's `character` says otherwise;
    /// the pools (`AbstractDungeon`'s card pools, relic tier lists and potion pool), the starter
    /// deck, the A14 max-HP loss, Match and Keep's class card and Note For Yourself's pref read
    /// it. Not in the canonical dump (the jar's dump has no `chosenClass` either).
    pub class: PlayerClass,
    /// `energy.energyMaster`.
    pub energy_master: i32,
    /// `energy.energy`: what `recharge` sets (J:core/EnergyManager.java).
    pub energy_recharge: i32,
    /// `EnergyPanel.totalCount` (cap 999).
    pub energy: i32,
    pub master_hand_size: i32,
    pub game_hand_size: i32,
    pub potion_slots: i32,
    /// One entry per slot: `None` for a `PotionSlot`.
    pub potions: Vec<Option<Potion>>,
    /// Acquisition order (the hook iteration order).
    pub relics: Vec<Relic>,
    /// Values: out-of-combat cards are not arena objects.
    pub master_deck: Vec<Card>,
    /// Top of the draw pile is the last element (`getTopCard`, J:cards/CardGroup.java:520-522).
    pub draw: Vec<CardRef>,
    pub hand: Vec<CardRef>,
    pub discard: Vec<CardRef>,
    pub exhaust: Vec<CardRef>,
    pub limbo: Vec<CardRef>,
    pub card_in_use: Option<CardRef>,
    pub end_turn_queued: bool,
    pub is_ending_turn: bool,
    pub damaged_this_combat: i32,
    /// The deprecated int `cardsPlayedThisTurn` (not the action manager's list).
    pub cards_played_this_turn: i32,
    /// `orbs` (:132): the orb slots, in list order (`crate::orbs`). No slots for every class
    /// outside combat and for every class but the Defect in it; canonical `player.orbs`, written
    /// when there is a slot (canonical_state.md §8).
    pub orbs: OrbSlots,
    /// `maxOrbs` (:134): 0 until a combat's `preBattlePrep`, which sets it to `masterMaxOrbs`
    /// ([`pre_battle_prep`]); it keeps its value after the combat, when `resetPlayer` has
    /// emptied `orbs`.
    pub max_orbs: i32,
    /// `masterMaxOrbs` (:133): the class's `CharSelectInfo.maxOrbs` (`initializeClass`, :343: 3
    /// for the Defect, else 0).
    pub master_max_orbs: i32,
    /// `stance` (:135). Neutral for every class until a `ChangeStanceAction` (the Watcher's
    /// cards; step S10).
    pub stance: PlayerStance,
}

crate::clone_fields!(Player {
    c,
    class,
    energy_master,
    energy_recharge,
    energy,
    master_hand_size,
    game_hand_size,
    potion_slots,
    potions,
    relics,
    master_deck,
    draw,
    hand,
    discard,
    exhaust,
    limbo,
    card_in_use,
    end_turn_queued,
    is_ending_turn,
    damaged_this_combat,
    cards_played_this_turn,
    orbs,
    max_orbs,
    master_max_orbs,
    stance,
});

impl Player {
    /// A player as `new Ironclad(..)` leaves the fields the CombatSpec does not set
    /// ([`create_character`] makes it the run's class).
    pub fn new() -> Player {
        use crate::generated::ui_consts::WIDTH;
        let mut c = CreatureCore::new(true);
        c.draw_x = WIDTH as f32 * 0.25;
        Player {
            c,
            class: PlayerClass::Ironclad,
            energy_master: 3,
            energy_recharge: 0,
            energy: 0,
            master_hand_size: 5,
            game_hand_size: 5,
            potion_slots: 3,
            potions: vec![None; 3],
            relics: Vec::new(),
            master_deck: Vec::new(),
            draw: Vec::with_capacity(16),
            hand: Vec::with_capacity(16),
            discard: Vec::with_capacity(16),
            exhaust: Vec::with_capacity(16),
            limbo: Vec::with_capacity(8),
            card_in_use: None,
            end_turn_queued: false,
            is_ending_turn: false,
            damaged_this_combat: 0,
            cards_played_this_turn: 0,
            orbs: OrbSlots::new(),
            max_orbs: 0,
            master_max_orbs: 0,
            stance: PlayerStance::NEUTRAL,
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Player::new()
    }
}

/// `hasRelic(id)` (:2314-2322).
pub fn has_relic(g: &Game, id: RelicId) -> bool {
    g.player.relics.iter().any(|r| r.id == id)
}

/// `hasPotion(id)` (:2333-2341): an empty `PotionSlot` has the id "Potion Slot".
pub fn has_potion(g: &Game, id: PotionId) -> bool {
    g.player.potions.iter().flatten().any(|p| p.id == id)
}

/// `obtainPotion(potionToObtain)` (:2434-2456): into the first empty slot (`PotionSlot`) in list
/// order; with none below `potionSlots`, nothing (`NOT ENOUGH POTION SLOTS`: a log line and the
/// top panel's red flash, display) and `false`. `setAsObtained(index)` sets `slot` (the index, as
/// in the engine), `isObtained` and the position; `flash()`, `playPotionSound()` (an unseeded
/// `MathUtils.random(2)`) and `flashRed()` are display.
pub fn obtain_potion(g: &mut Game, potion_to_obtain: Potion) -> bool {
    // `for (p : potions) { if (p instanceof PotionSlot) break; index++; }`
    let index = g
        .player
        .potions
        .iter()
        .position(Option::is_none)
        .unwrap_or(g.player.potions.len());
    if (index as i32) < g.player.potion_slots {
        // `potions.set(index, …)`: a spec has exactly `potion_slots` entries (Java would throw
        // past the list's end; no in-scope path grows `potionSlots` without a slot).
        g.player.potions[index] = Some(potion_to_obtain);
        true
    } else {
        false
    }
}

/// `gainGold(amount)` (:799-814): nothing with Ectoplasm (its flash is cosmetic) or for
/// `amount <= 0` (a logger line); else `gold += amount` (`CardCrawlGame.goldGained` is metrics)
/// and every relic's `onGainGold()`. Not Java: a gain while the room is in COMBAT also adds to
/// `tally.gold_gained_combat` (the env's events).
pub fn gain_gold(g: &mut Game, amount: i32) {
    if has_relic(g, RelicId::Ectoplasm) {
        // getRelic("Ectoplasm").flash(): cosmetic
    } else if amount <= 0 {
        // logger.info("NEGATIVE MONEY???")
    } else {
        g.player.c.gold = g.player.c.gold.wrapping_add(amount);
        if g.room.phase == RoomPhase::Combat {
            g.tally.gold_gained_combat += amount as i64; // not Java: game::Tally
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_gain_gold(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
}

/// `loseGold(goldAmount)` (:773-796): in a ShopRoom every relic's `onSpendGold()` first; the
/// purchase sound elsewhere out of combat is cosmetic; for `goldAmount > 0`, `gold -=
/// goldAmount` floored at 0 and every relic's `onLoseGold()`.
pub fn lose_gold(g: &mut Game, gold_amount: i32) {
    if g.room.class == crate::rooms::RoomClass::ShopRoom {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_spend_gold(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    // !(ShopRoom) && phase != COMBAT: CardCrawlGame.sound.play("EVENT_PURCHASE"): display
    if gold_amount > 0 {
        g.player.c.gold = g.player.c.gold.wrapping_sub(gold_amount);
        if g.player.c.gold < 0 {
            g.player.c.gold = 0;
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_lose_gold(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    // else logger.info("NEGATIVE MONEY???")
}

/// `loseRelic(targetID)` (:2372-2394): false without the relic; else every copy's `onUnequip()`
/// (the last copy is the one removed), `relics.remove(toRemove)`, `reorganizeRelics()`
/// (positions: display).
pub fn lose_relic(g: &mut Game, target: RelicId) -> bool {
    lose_relic_taking(g, target).is_some()
}

/// [`lose_relic`] returning the removed object (after every copy's `onUnequip()`), which a holder
/// that keeps Java's reference stores (N'loth's `choice1`/`choice2`,
/// `crate::canonical::fields::EventRelic`); `None` when the player has no such relic.
pub fn lose_relic_taking(g: &mut Game, target: RelicId) -> Option<Relic> {
    if !has_relic(g, target) {
        return None;
    }
    let mut to_remove = None;
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        if g.player.relics[i].id == target {
            relics::on_unequip(g, i);
            to_remove = Some(i);
        }
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    to_remove.map(|i| g.player.relics.remove(i))
}

/// `isCursed()` (:821-831): a CURSE card in the master deck other than Necronomicurse, Curse
/// of the Bell and Ascender's Bane (Java compares `cardID` by reference, which is the id test:
/// every card's `cardID` is the interned literal of its constructor).
pub fn is_cursed(g: &Game) -> bool {
    let mut cursed = false;
    for c in &g.player.master_deck {
        if c.card_type() == CardType::Curse
            && !matches!(
                c.id,
                CardId::Necronomicurse | CardId::CurseOfTheBell | CardId::AscendersBane
            )
        {
            cursed = true;
        }
    }
    cursed
}

/// `relicsDoneAnimating()` (:2699-2707): no relic with `!isDone` (R-RELIC's pending fly-ins).
pub fn relics_done_animating(g: &Game) -> bool {
    g.player.relics.iter().all(|r| r.is_done)
}

/// `getRandomPotion()` (:2720-2735): the held potions (no `PotionSlot`) shuffled with
/// `new Random(miscRng.randomLong())`; the first, as its slot; `None` with no potion held.
pub fn get_random_potion(g: &mut Game) -> Option<usize> {
    let mut list: Vec<usize> = g
        .player
        .potions
        .iter()
        .enumerate()
        .filter(|(_, p)| p.is_some())
        .map(|(s, _)| s)
        .collect();
    if list.is_empty() {
        return None;
    }
    let seed = rng!(
        g,
        MiscRng.random_long(),
        site!("AbstractPlayer#getRandomPotion")
    );
    let mut r = JavaUtilRandom::new(seed);
    java_shuffle(&mut list, &mut r);
    Some(list[0])
}

/// `removePotion(potionOption)` (:2737-2742): the slot becomes a `PotionSlot`.
pub fn remove_potion(g: &mut Game, slot: usize) {
    if slot < g.player.potions.len() {
        g.player.potions[slot] = None;
    }
}

/// `getRelic(id)` as an index into `player.relics`.
pub fn get_relic(g: &Game, id: RelicId) -> Option<usize> {
    g.player.relics.iter().position(|r| r.id == id)
}

/// `CardCrawlGame.createCharacter(class)` → `characterManager.recreateCharacter(class)` → the
/// class's `newInstance()` (J:core/CardCrawlGame.java:1095-1103; `new Ironclad(name)`,
/// J:characters/Ironclad.java:47-67, and its three twins `TheSilent.java:48-71`,
/// `Defect.java:48-69`, `Watcher.java:61-88`): `AbstractPlayer(name, class)` (:177-200) and
/// `initializeClass` (:313-356) on the fresh [`Player`] of `Game::new`, with the class's row of
/// the generated character table ([`PlayerClass::def`]: what `getLoadout()`, `getStartingRelics()`
/// and the class's `EnergyManager` give). The name, title, `drawY`, images, hitbox, animation and
/// `dialogX/Y` are display; `loadPrefs` is profile (the one pref a run reads from the class's
/// file is `ASCENSION_LEVEL`, `abstract_dungeon::pref_ascension_level`). Nothing draws RNG.
pub fn create_character(g: &mut Game, class: PlayerClass) {
    use crate::generated::ui_consts::SCALE;
    let def = class.def();
    // :180 drawX = Settings.WIDTH * 0.25F (Player::new); :182 chosenClass; :183 isPlayer.
    g.player.class = class;
    // initializeStarterRelics(class) (:404-425): getStartingRelics() is the class's one starter
    // (Burning Blood, Ring of the Snake, Cracked Core, PureWater); the Cursed Run and
    // ControlledChaos mods are off; each relic is
    // RelicLibrary.getRelic(s).makeCopy().instantObtain(this, index, false)
    // (J:relics/AbstractRelic.java:210-243: isDone, isObtained, the slot; no onEquip; the
    // Circlet short-circuit needs Circlet), then relicsToRemoveOnStart.addAll(relics).
    g.player.relics.clear();
    for &id in def.starting_relics {
        let mut r = Relic::make_copy(id);
        r.is_done = true;
        r.is_obtained = true;
        g.player.relics.push(r);
    }
    g.relics_to_remove_on_start
        .extend_from_slice(def.starting_relics);
    // :187-194 loadPrefs(); the A11 potion slot; one PotionSlot per slot.
    g.player.potion_slots = 3; // `public int potionSlots = 3` (:122)
    if g.ascension_level >= 11 {
        g.player.potion_slots -= 1;
    }
    g.player.potions.clear();
    for _ in 0..g.player.potion_slots {
        g.player.potions.push(None);
    }
    // The subclass constructor between `super(..)` and `initializeClass`: the Defect alone moves
    // `drawX` (`this.drawX = this.drawX + 5.0F * Settings.scale`, J:characters/Defect.java:50;
    // its and the Watcher's `drawY` shifts are display). `drawX` is dumped, and it stays so
    // until the first room transition's `movePosition` (J:dungeons/AbstractDungeon.java:1930-1932):
    // through Neow's room.
    if class == PlayerClass::Defect {
        g.player.c.draw_x += 5.0 * SCALE;
    }
    // initializeClass(…, getLoadout(), …, new EnergyManager(3)) (:313-356) with the class's
    // CharSelectInfo(name, text, hp, hp, orbs, 99, 5, …) (J:characters/Ironclad.java:108,
    // TheSilent.java:111, Defect.java:108, Watcher.java:138): maxHealth, startingMaxHP,
    // currentHealth, masterMaxOrbs (:343), energy, masterHandSize, gameHandSize, gold,
    // displayGold; the hitbox is display. masterMaxOrbs is `CharacterDef::orb_slots`: 3 for
    // the Defect, else 0 (the `Diverse` / `Chimera` / `Blue Cards` mods that give the others
    // one slot are off).
    g.player.c.max_hp = def.max_hp;
    g.player.c.hp = def.max_hp;
    g.player.master_max_orbs = def.orb_slots;
    g.player.energy_master = def.energy;
    g.player.master_hand_size = def.hand_size;
    g.player.game_hand_size = g.player.master_hand_size;
    g.player.c.gold = def.gold;
    g.player.master_deck.clear();
    // The new object's field initialisers (:132, :134-135): no orbs, `maxOrbs` 0, the Neutral
    // stance.
    g.player.orbs.clear();
    g.player.max_orbs = 0;
    g.player.stance = PlayerStance::NEUTRAL;
}

/// `initializeStarterDeck()` (:358-400): `getStartingDeck()` of the player's class (the
/// generated [`PlayerClass::def`]: the Ironclad's five Strike_R, four Defend_R and Bash,
/// J:characters/Ironclad.java:86-99; the Silent's twelve cards, the Defect's and the Watcher's
/// ten), each `CardLibrary.getCard(chosenClass, s).makeCopy()` added to the top of the master
/// deck (the Draft/Chimera/SealedDeck/Shiny/Insanity mods are off); `markCardAsSeen` is profile.
pub fn initialize_starter_deck(g: &mut Game) {
    use crate::helpers::card_library;
    for &id in g.player.class.def().starting_deck {
        let c = card_library::get_card_make_copy_in(g, id);
        g.player.master_deck.push(c);
    }
}

/// `heal(int)` (:1774-1784): the base heal, then the bloodied re-check.
pub fn heal(g: &mut Game, heal_amount: i32) {
    creature::heal(g, Creature::Player, heal_amount, true);
    if (g.player.c.hp as f32) > (g.player.c.max_hp as f32) / 2.0 && g.player.c.is_bloodied {
        g.player.c.is_bloodied = false;
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_not_bloodied(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
}

/// `gainEnergy(e)` (:1786-1789).
pub fn gain_energy(g: &mut Game, e: i32) {
    energy_panel::add_energy(g, e);
    // hand.glowCheck(): cosmetic
}

/// `EnergyManager.recharge()` (J:core/EnergyManager.java).
pub fn energy_recharge(g: &mut Game) {
    if let Some(i) = get_relic(g, RelicId::IceCream) {
        if g.player.energy > 0 {
            let _ = i; // flash
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
        let e = g.player.energy_recharge;
        energy_panel::add_energy(g, e);
    } else if has_power(g, Creature::Player, PowerId::Conserve) {
        if g.player.energy > 0 {
            let a = ReducePowerAction::by_id(
                Some(Creature::Player),
                Some(Creature::Player),
                PowerId::Conserve,
                1,
            );
            add_to_top(g, Action::ReducePower(a));
        }
        let e = g.player.energy_recharge;
        energy_panel::add_energy(g, e);
    } else {
        let e = g.player.energy_recharge;
        energy_panel::set_energy(g, e);
    }
    let e = g.player.energy_recharge;
    game_action_manager::update_energy_gain(g, e);
}

/// `EnergyManager.prep()`.
pub fn energy_prep(g: &mut Game) {
    g.player.energy_recharge = g.player.energy_master;
    g.player.energy = 0;
}

/// `EnergyManager.use(e)` → `EnergyPanel.useEnergy(e)`.
pub fn energy_use(g: &mut Game, e: i32) {
    energy_panel::use_energy(g, e);
}

/// `onCardDrawOrDiscard()` (:1530-1549).
pub fn on_card_draw_or_discard(g: &mut Game) {
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let p = g.player.c.powers[i];
        powers::on_draw_or_discard(g, p);
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_draw_or_discard(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    if has_power(g, Creature::Player, PowerId::Corruption) {
        for i in 0..g.player.hand.len() {
            let c = g.player.hand[i];
            let card = &mut g.cards[c];
            if card.card_type() == CardType::Skill && card.cost_for_turn != 0 {
                abstract_card::modify_cost_for_combat(card, -9);
            }
        }
    }
    card_group::apply_powers_hand(g);
    // hand.glowCheck(): cosmetic
}

/// `releaseCard()` (:1497-1528): UI state, then `hand.refreshHandLayout()`.
pub fn release_card(g: &mut Game) {
    // hoveredCard is always null in the engine (no mouse).
    card_group::refresh_hand_layout(g);
}

/// `useCard(c, monster, energyOnUse)` (:1551-1582).
pub fn use_card(g: &mut Game, c: CardRef, monster: Option<MonRef>, energy_on_use: i32) {
    // useFastAttackAnimation: cosmetic
    abstract_card::calculate_card_damage(g, c, monster);
    {
        let card = &mut g.cards[c];
        if card.cost == -1 && g.player.energy < energy_on_use && !card.ignore_energy_on_use {
            card.energy_on_use = g.player.energy;
        }
        if card.cost == -1 && card.is_in_autoplay {
            card.free_to_play_once = true;
        }
    }
    abstract_card::use_(g, c, monster);
    let uca = UseCardAction::new(g, c, monster.map(Creature::Monster));
    game_action_manager::add_to_bottom(g, Action::UseCard(uca));
    if !g.cards[c].dont_trigger_on_use {
        card_group::trigger_on_other_card_played_hand(g, c);
    }
    card_group::remove_card(&mut g.player.hand, c);
    g.player.card_in_use = Some(c);
    // target_x/target_y: layout
    let card = &g.cards[c];
    if card.cost_for_turn > 0
        && !abstract_card::free_to_play(g, c)
        && !card.is_in_autoplay
        && (!has_power(g, Creature::Player, PowerId::Corruption)
            || card.card_type() != CardType::Skill)
    {
        let e = g.cards[c].cost_for_turn;
        energy_use(g, e);
    }
    // endTurnButton.isGlowing when !hand.canUseAnyCard(): cosmetic
}

/// `damage(DamageInfo info)` (:1584-1742).
pub fn damage(g: &mut Game, info: &mut DamageInfo) {
    let me = Creature::Player;
    let mut damage_amount = info.output;
    if damage_amount < 0 {
        damage_amount = 0;
    }
    if damage_amount > 1 && has_power(g, me, PowerId::IntangiblePlayer) {
        damage_amount = 1;
    }
    damage_amount = creature::decrement_block(g, me, info, damage_amount);
    if info.owner == Some(me) {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            damage_amount = relics::on_attack_to_change_damage(g, i, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    if let Some(owner) = info.owner {
        let mut i = 0;
        while i < g.core(owner).powers.len() {
            let cme_len = g.core(owner).powers.len();
            let p = g.core(owner).powers[i];
            damage_amount = powers::on_attack_to_change_damage(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(owner).powers.len(), i);
        }
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        damage_amount = relics::on_attacked_to_change_damage(g, i, info, damage_amount);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let p = g.player.c.powers[i];
        damage_amount = powers::on_attacked_to_change_damage(g, p, info, damage_amount);
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
    if info.owner == Some(me) {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_attack(g, i, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    if let Some(owner) = info.owner {
        let mut i = 0;
        while i < g.core(owner).powers.len() {
            let cme_len = g.core(owner).powers.len();
            let p = g.core(owner).powers[i];
            powers::on_attack(g, p, info, damage_amount, me);
            i += 1;
            crate::cme_guard!(cme_len, g.core(owner).powers.len(), i);
        }
        let mut i = 0;
        while i < g.player.c.powers.len() {
            let cme_len = g.player.c.powers.len();
            let p = g.player.c.powers[i];
            damage_amount = powers::on_attacked(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            damage_amount = relics::on_attacked(g, i, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        damage_amount = relics::on_lose_hp_last(g, i, damage_amount);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    g.player.c.last_damage_taken = damage_amount.min(g.player.c.hp);
    if damage_amount > 0 {
        let mut i = 0;
        while i < g.player.c.powers.len() {
            let cme_len = g.player.c.powers.len();
            let p = g.player.c.powers[i];
            damage_amount = powers::on_lose_hp(g, p, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_lose_hp(g, i, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        let mut i = 0;
        while i < g.player.c.powers.len() {
            let cme_len = g.player.c.powers.len();
            let p = g.player.c.powers[i];
            powers::was_hp_lost(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::was_hp_lost(g, i, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        if let Some(owner) = info.owner {
            let mut i = 0;
            while i < g.core(owner).powers.len() {
                let cme_len = g.core(owner).powers.len();
                let p = g.core(owner).powers[i];
                powers::on_inflict_damage(g, p, info, damage_amount, me);
                i += 1;
                crate::cme_guard!(cme_len, g.core(owner).powers.len(), i);
            }
        }
        // useStaggerAnimation: cosmetic
        if info.ty == DamageType::HpLoss {
            g.am.hp_loss_this_combat += damage_amount;
        }
        g.am.damage_received_this_turn += damage_amount;
        g.am.damage_received_this_combat += damage_amount;
        g.tally.player_damage_received += damage_amount as i64; // not Java: game::Tally
        if damage_amount > 0 {
            g.tally.player_hits[crate::game::damage_kind(info.ty)] += 1; // not Java: game::Tally
        }
        g.player.c.hp -= damage_amount;
        if damage_amount > 0 && g.room.phase == crate::generated::enums::RoomPhase::Combat {
            update_cards_on_damage(g);
            g.player.damaged_this_combat += 1;
        }
        // StrikeEffect: cosmetic
        if g.player.c.hp < 0 {
            g.player.c.hp = 0;
        }
        // (else) BorderFlashEffect, healthBarUpdatedEvent: cosmetic
        if (g.player.c.hp as f32) <= (g.player.c.max_hp as f32) / 2.0 && !g.player.c.is_bloodied {
            g.player.c.is_bloodied = true;
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_bloodied(g, i);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        if g.player.c.hp < 1 {
            if !has_relic(g, RelicId::MarkOfTheBloom) {
                if has_potion(g, PotionId::FairyPotion) {
                    // :1708-1715: the first Fairy in a Bottle in slot order.
                    let mut s = 0;
                    while s < g.player.potions.len() {
                        if g.player.potions[s]
                            .as_ref()
                            .is_some_and(|p| p.id == PotionId::FairyPotion)
                        {
                            // p.flash(): display
                            g.player.c.hp = 0;
                            g.tally.saved_fairy += 1; // not Java: game::Tally
                            potions::use_(g, s, Some(me));
                            // `p.slot` is the index the potion was obtained at.
                            top_panel::destroy_potion(g, s);
                            return;
                        }
                        s += 1;
                    }
                } else if let Some(i) = get_relic(g, RelicId::LizardTail)
                    && g.player.relics[i].counter == -1
                {
                    // `getRelic("Lizard Tail")`: the first one, for the counter test and the call.
                    g.player.c.hp = 0;
                    g.tally.saved_lizard += 1; // not Java: game::Tally
                    relics::on_trigger(g, i);
                    return;
                }
            }
            g.player.c.is_dead = true;
            death_screen::open(g);
            g.player.c.hp = 0;
            if g.player.c.block > 0 {
                creature::lose_block_all(g, me);
            }
        }
    }
    // else: BlockedWordEffect / HbBlockBrokenEffect / StrikeEffect: cosmetic
}

/// `updateCardsOnDamage()` (:1744-1758): hand, discard pile, draw pile.
fn update_cards_on_damage(g: &mut Game) {
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        abstract_card::took_damage(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
    let mut i = 0;
    while i < g.player.discard.len() {
        let cme_len = g.player.discard.len();
        let c = g.player.discard[i];
        abstract_card::took_damage(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.discard.len(), i);
    }
    let mut i = 0;
    while i < g.player.draw.len() {
        let cme_len = g.player.draw.len();
        let c = g.player.draw[i];
        abstract_card::took_damage(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.draw.len(), i);
    }
}

/// `draw(numCards)` (:1870-1895).
pub fn draw_n(g: &mut Game, num_cards: i32) {
    for _ in 0..num_cards {
        if g.player.draw.is_empty() {
            // "ERROR: How did this happen?" (logged)
        } else {
            // Not Java: the free-kill guard (`crate::free_kill`): a top card at a hidden position
            // is read.
            if g.fk.on {
                crate::free_kill::note_top_card(g);
            }
            let c = *g.player.draw.last().unwrap();
            // Not Java (game::Tally, the preview's counters): whether the top card's position was
            // public before the draw moved it (under Frozen Eye the whole order is).
            if g.know.draw.is_known(c) || has_relic(g, RelicId::FrozenEye) {
                g.tally.draws_known += 1;
            } else {
                g.tally.draws_hidden += 1;
            }
            // current_x/y, setAngle, lighten, drawScale: layout
            abstract_card::trigger_when_drawn(g, c);
            card_group::add_to_hand(g, c);
            g.player.draw.pop();
            g.know.draw.pop_top(); // not Java: crate::know
            let mut i = 0;
            while i < g.player.c.powers.len() {
                let cme_len = g.player.c.powers.len();
                let p = g.player.c.powers[i];
                powers::on_card_draw(g, p, c);
                i += 1;
                crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
            }
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_card_draw(g, i, c);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
    }
}

/// `draw()` (:1897-1905).
pub fn draw(g: &mut Game) {
    if g.player.hand.len() == 10 {
        // createHandIsFullDialog: UI
    } else {
        draw_n(g, 1);
        on_card_draw_or_discard(g);
    }
}

/// `preBattlePrep()` (:1795-1844).
pub fn pre_battle_prep(g: &mut Game) {
    pre_battle_prep_with(g, true);
}

/// `preBattlePrep()` without the arena's reset (the one departure from [`pre_battle_prep`], which
/// is Rust's memory policy, not Java): for a `preBattlePrep()` inside the combat's own monster
/// group, Colosseum's `reopen()` after its first fight (J:events/city/Colosseum.java:85-95). The
/// group object stays (`enterImageFromCombat` empties its list), so the canonical orphan registry
/// keeps the first fight's cards, which become orphans at the next dump point
/// (canonical_state.md §5.4) and must stay readable; the next group's `preBattlePrep` drops them.
pub fn pre_battle_prep_keeping_arena(g: &mut Game) {
    pre_battle_prep_with(g, false);
}

fn pre_battle_prep_with(g: &mut Game, reset_arena: bool) {
    // Not Java: the content gate of the one relic acquisition that has none (DESIGN §7.8's rule
    // for unported content, `relics::content_gate`). A run's starter relic enters `player.relics`
    // in [`create_character`] ungated, so that a run of a class whose content is not ported yet
    // still starts and plays what needs no class of its own (Neow, the map, an event): no
    // starter overrides a hook that runs before a fight (each has its one battle hook,
    // J:relics/BurningBlood.java:21, SnakeRing.java:21, CrackedCore.java:19, PureWater.java:21),
    // so until here the base bodies are the Java. A fight is where the relic's class is first
    // needed: a held relic that is not ported stops the episode `Unimplemented` with its id.
    // Every other path into `player.relics` is gated at the acquisition, and a spec is refused
    // by `CombatSpec::validate`, so this fires for an unported starter relic only. The master
    // deck's cards the same way (`abstract_card::content_gate`): a card held from the run's start
    // (or taken from a reward, which is not gated) is first used by the fight. A stopped gate
    // returns before anything below runs a class's body (an unported class's body is a stub's
    // `todo!`: Cracked Core's `atPreBattle` in `apply_pre_combat_logic`); every caller then ends
    // its pass and `settle` stops at the error.
    for i in 0..g.player.relics.len() {
        let id = g.player.relics[i].id;
        if !relics::content_gate(g, id) {
            return;
        }
    }
    for i in 0..g.player.master_deck.len() {
        let id = g.player.master_deck[i].id;
        if !abstract_card::content_gate(g, id) {
            return;
        }
    }
    // COMBAT_TIP pinned seen (O7)
    game_action_manager::clear(g);
    g.player.damaged_this_combat = 0;
    g.player.cards_played_this_turn = 0;
    // :1804-1806: the class's slots, empty (none for a class without them).
    g.player.max_orbs = 0;
    g.player.orbs.clear();
    let slots = g.player.master_max_orbs;
    increase_max_orb_slots(g, slots, false);
    g.player.c.is_bloodied = g.player.c.hp <= g.player.c.max_hp / 2;
    // poisonKillCount: achievement bookkeeping
    g.am.player_hp_last_turn = g.player.c.hp;
    g.player.end_turn_queued = false;
    g.player.game_hand_size = g.player.master_hand_size;
    g.player.card_in_use = None;
    // The combat's card objects start here (DESIGN §2.2): the arena is cleared before the
    // copies of the master deck are made. Not Java: a card a relic still holds after it left the
    // master deck (a Bottled relic's `card`, `relics::keep_removed_master_card`) is no combat
    // object, so it moves into the new arena.
    if reset_arena {
        relics::clear_arena_keeping_held_cards(g);
    }
    // Capacity for the combat's card objects and piles, reserved here so that the decision path
    // does not allocate (DESIGN §11; a no-op once a reused game has it). The 64 spare card slots
    // cover the card objects a combat makes (Nilry's Codex about five a turn, a Discovery potion
    // nine or more, Sentries' Dazed and Hexaghost's Burns about three a turn) for some dozen turns
    // before the arena first grows. Each pile gets the arena's room: any of the combat's cards
    // can end in one pile (the generated statuses pile up in the exhaust pile, or cycle through
    // the draw and discard piles), so no pile grows before the arena does.
    let n = g.player.master_deck.len();
    g.cards.slots.reserve(n + 64);
    for pile in [
        &mut g.player.draw,
        &mut g.player.discard,
        &mut g.player.exhaust,
    ] {
        pile.reserve(n + 64);
    }
    card_group::initialize_deck(g);
    g.ui.end_turn_enabled = false;
    g.player.hand.clear();
    g.player.discard.clear();
    g.player.exhaust.clear();
    // ((SlaversCollar) getRelic("SlaversCollar")).beforeEnergyPrep(): the first copy.
    if let Some(i) = get_relic(g, RelicId::SlaversCollar) {
        relics::before_energy_prep(g, i);
    }
    energy_prep(g);
    g.player.c.powers.clear();
    g.player.is_ending_turn = false;
    // Lethality/Terminal mods: not in scope
    monster_group::use_pre_battle_action(g);
    // :1838-1840 `isFinalActAvailable && getCurrMapNode().hasEmeraldKey`:
    // `getCurrRoom().applyEmeraldEliteBuff()`, empty in the base room (J:rooms/AbstractRoom.java:
    // 109-110) and the burning elite's buff in a MonsterRoomElite (a `mapRng` draw). Off with the
    // final act off, and a scenario's map node never holds the emerald key.
    if g.final_act.available
        && crate::map::curr_node_has_emerald_key(g)
        && g.room.class == crate::rooms::RoomClass::MonsterRoomElite
    {
        crate::rooms::monster_room_elite::apply_emerald_elite_buff(g);
    }
    add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
    apply_pre_combat_logic(g);
}

/// `applyPreCombatLogic()` (:2214-2220).
pub fn apply_pre_combat_logic(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::at_pre_battle(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `applyStartOfCombatLogic()` (:2222-2234).
pub fn apply_start_of_combat_logic(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::at_battle_start(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `applyStartOfCombatPreDrawLogic()` (:2236-2242).
pub fn apply_start_of_combat_pre_draw_logic(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::at_battle_start_pre_draw(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `applyStartOfTurnRelics()` (:2244-2258): `stance.atStartOfTurn()` first (:2245; Divinity
/// queues its return to Neutral, NeutralStance's is the empty base body), then the relics.
pub fn apply_start_of_turn_relics(g: &mut Game) {
    crate::stances::at_start_of_turn(g, g.player.stance.id());
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::at_turn_start(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `applyStartOfTurnPostDrawRelics()` (:2260-2266).
pub fn apply_start_of_turn_post_draw_relics(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::at_turn_start_post_draw(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `applyStartOfTurnPreDrawCards()` (:2268-2274).
pub fn apply_start_of_turn_pre_draw_cards(g: &mut Game) {
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        abstract_card::at_turn_start_pre_draw(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
}

/// `applyStartOfTurnCards()` (:2276-2294): draw pile, hand, discard pile.
pub fn apply_start_of_turn_cards(g: &mut Game) {
    let mut i = 0;
    while i < g.player.draw.len() {
        let cme_len = g.player.draw.len();
        let c = g.player.draw[i];
        abstract_card::at_turn_start(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.draw.len(), i);
    }
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        abstract_card::at_turn_start(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
    let mut i = 0;
    while i < g.player.discard.len() {
        let cme_len = g.player.discard.len();
        let c = g.player.discard[i];
        abstract_card::at_turn_start(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.discard.len(), i);
    }
}

/// `triggerEvokeAnimation(slot)` (:2498-2502): the orb's `triggerEvokeAnimation()`, a sound and
/// a cosmetic effect in each orb class. Its one Java caller, `AnimateOrbAction`, is a cosmetic
/// placeholder in the engine (`actions::cosmetic`), so nothing calls this; it is ported for the
/// record of the player's orb methods.
pub fn trigger_evoke_animation(g: &mut Game, slot: usize) {
    if g.player.max_orbs > 0 {
        orbs::trigger_evoke_animation(g, slot);
    }
}

/// `evokeOrb()` (:2504-2519): with a first slot that holds an orb, its `onEvoke()`, then every
/// later slot moves one place towards the front (`Collections.swap(orbs, i, i - 1)` for
/// `i = 1..size`: a rotation to the left) and the last slot becomes a new `EmptyOrbSlot`.
/// `setSlot` (each orb's position) is display.
pub fn evoke_orb(g: &mut Game) {
    if !g.player.orbs.is_empty() && !g.player.orbs.as_slice()[0].is_empty_slot() {
        orbs::on_evoke(g, 0);
        // `new EmptyOrbSlot()` draws its angle on the unseeded `MathUtils` (render).
        let orb_slot = Orb::EMPTY;
        let slots = g.player.orbs.as_mut_slice();
        slots.rotate_left(1);
        let last = slots.len() - 1;
        slots[last] = orb_slot;
    }
}

/// `evokeNewestOrb()` (:2521-2525): the last slot's `onEvoke()` when it holds an orb; the orb
/// stays. No class of the game calls it.
pub fn evoke_newest_orb(g: &mut Game) {
    if !g.player.orbs.is_empty() {
        let last = g.player.orbs.len() - 1;
        if !g.player.orbs.as_slice()[last].is_empty_slot() {
            orbs::on_evoke(g, last);
        }
    }
}

/// `evokeWithoutLosingOrb()` (:2527-2531): the first slot's `onEvoke()` when it holds an orb;
/// the orb stays.
pub fn evoke_without_losing_orb(g: &mut Game) {
    if !g.player.orbs.is_empty() && !g.player.orbs.as_slice()[0].is_empty_slot() {
        orbs::on_evoke(g, 0);
    }
}

/// `removeNextOrb()` (:2533-2547): [`evoke_orb`] without the `onEvoke()`: the first orb leaves,
/// the others move one place towards the front, the last slot is a new `EmptyOrbSlot` (the
/// two-argument constructor: the same empty slot at the removed orb's position, display).
pub fn remove_next_orb(g: &mut Game) {
    if !g.player.orbs.is_empty() && !g.player.orbs.as_slice()[0].is_empty_slot() {
        let orb_slot = Orb::EMPTY;
        let slots = g.player.orbs.as_mut_slice();
        slots.rotate_left(1);
        let last = slots.len() - 1;
        slots[last] = orb_slot;
    }
}

/// `hasEmptyOrb()` (:2549-2561): whether a slot is an `EmptyOrbSlot`.
pub fn has_empty_orb(g: &Game) -> bool {
    g.player.orbs.as_slice().iter().any(Orb::is_empty_slot)
}

/// `hasOrb()` (:2563-2565): whether the first slot holds an orb.
pub fn has_orb(g: &Game) -> bool {
    match g.player.orbs.as_slice().first() {
        None => false,
        Some(o) => !o.is_empty_slot(),
    }
}

/// `filledOrbCount()` (:2567-2577): the slots that hold an orb.
pub fn filled_orb_count(g: &Game) -> i32 {
    let mut orb_count = 0;
    for o in g.player.orbs.as_slice() {
        if !o.is_empty_slot() {
            orb_count += 1;
        }
    }
    orb_count
}

/// `channelOrb(orbToSet)` (:2579-2630). Without slots, nothing (the thought bubble is a
/// cosmetic effect). With an empty slot, the orb goes into the first one, both channel lists
/// count it and `orbToSet.applyFocus()` runs on it. With every slot full, three actions go to
/// the top of the queue in Java's order, `ChannelAction(orbToSet)`, `EvokeOrbAction(1)`,
/// `AnimateOrbAction(1)`, so they run reversed: the animation, the evoke that frees the last
/// slot, then the channel again.
///
/// **An orb whose class is not ported stops the episode** (`content_missing` with the class's
/// id) before the orb reaches a slot, a list or a hook: every dispatcher would run the stub's
/// body. A ported class's code builds only ported orbs (docs/PORTING.md step 7), so the gate is
/// for a caller that hands in an orb value it did not get from [`orbs::try_new`].
///
/// Dead in Java, ported as constants: `hasRelic("Dark Core")` (:2584-2586) is false, no relic
/// has that id; `p.onChannel(orbToSet)` over the player's powers (:2600-2602) has no overrider
/// (census hooks.tsv), so the loop runs empty bodies. The `plasmaCount == 9` achievement
/// (:2606-2620) is not game state.
pub fn channel_orb(g: &mut Game, orb_to_set: Orb) {
    if !orbs::content_gate(g, orb_to_set.id) {
        return;
    }
    if g.player.max_orbs <= 0 {
        // ThoughtBubble(MSG[4]): cosmetic
    } else {
        // :2583 `if (this.maxOrbs > 0)`: true in this branch.
        // :2584 `hasRelic("Dark Core") && !(orbToSet instanceof Dark)`: false (above).
        let mut index = None;
        for (i, o) in g.player.orbs.as_slice().iter().enumerate() {
            if o.is_empty_slot() {
                index = Some(i);
                break;
            }
        }
        if let Some(index) = index {
            // cX, cY, setSlot: position; playChannelSFX: sound
            g.player.orbs.as_mut_slice()[index] = orb_to_set;
            // :2600-2602 the powers' `onChannel`: no overrider (above).
            g.am.orbs_channeled_this_combat.add(orb_to_set.id);
            g.am.orbs_channeled_this_turn.add(orb_to_set.id);
            // :2606-2620 the NEON achievement: not game state
            orbs::apply_focus(g, index);
        } else {
            add_to_top(g, Action::Channel(ChannelAction::new(orb_to_set)));
            add_to_top(g, Action::EvokeOrb(EvokeOrbAction::new(1)));
            // AnimateOrbAction(1): a cosmetic placeholder holds its queue slot.
            add_to_top(g, Action::cosmetic(CosmeticClass::AnimateOrb));
        }
    }
}

/// `applyStartOfTurnOrbs()` (:2669-2679): each orb's `onStartOfTurn()` in slot order, then
/// Gold-Plated Cables' second call on the first orb (`hasRelic("Cables")`, read by id, and slot
/// 0 not an `EmptyOrbSlot`). A player without orb slots runs nothing.
pub fn apply_start_of_turn_orbs(g: &mut Game) {
    if !g.player.orbs.is_empty() {
        // An enhanced-for over `this.orbs` (:2671-2673); no `onStartOfTurn` changes the list.
        let mut i = 0;
        while i < g.player.orbs.len() {
            let cme_len = g.player.orbs.len();
            orbs::on_start_of_turn(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.orbs.len(), i);
        }
        if has_relic(g, RelicId::Cables) && !g.player.orbs.as_slice()[0].is_empty_slot() {
            orbs::on_start_of_turn(g, 0);
        }
    }
}

/// `increaseMaxOrbSlots(amount, playSfx)` (:2632-2650): nothing at ten slots (the thought bubble
/// is a cosmetic effect); else `maxOrbs += amount` and `amount` new `EmptyOrbSlot`s at the end of
/// the list. The sound and each orb's `setSlot` (its position) are display.
pub fn increase_max_orb_slots(g: &mut Game, amount: i32, _play_sfx: bool) {
    if g.player.max_orbs == orbs::MAX_ORBS as i32 {
        // ThoughtBubble(MSG[3]): cosmetic
    } else {
        g.player.max_orbs += amount;
        for _ in 0..amount {
            g.player.orbs.push(Orb::EMPTY);
        }
    }
}

/// `decreaseMaxOrbSlots(amount)` (:2652-2667): with slots, `maxOrbs -= amount`, floored at 0,
/// and **the last slot is removed, once, whatever `amount` is and whatever the slot holds** (an
/// orb in it is lost without its `onEvoke()`). Its one Java caller passes 1
/// (J:actions/defect/DecreaseMaxOrbAction.java:18). `setSlot` is display.
pub fn decrease_max_orb_slots(g: &mut Game, amount: i32) {
    if g.player.max_orbs > 0 {
        g.player.max_orbs = g.player.max_orbs.wrapping_sub(amount);
        if g.player.max_orbs < 0 {
            g.player.max_orbs = 0;
        }
        if !g.player.orbs.is_empty() {
            g.player.orbs.pop();
        }
    }
}

/// `onVictory()` (:2296-2312).
pub fn on_victory(g: &mut Game) {
    if !g.player.c.is_dying {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_victory(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        let mut i = 0;
        while i < g.player.c.powers.len() {
            let cme_len = g.player.c.powers.len();
            let p = g.player.c.powers[i];
            powers::on_victory(g, p);
            i += 1;
            crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
        }
    }
    g.player.damaged_this_combat = 0;
}

/// `updateInput()` (:833-971): of the mouse and keyboard handling, only the end-turn transition
/// is logic (V2, V24). The hovered/dragged card is always null in the engine.
pub fn update_input(g: &mut Game) {
    if !g.player.end_turn_queued {
        // clickAndDragCards / hover logic: UI
    } else if g.am.card_queue.is_empty() && !g.am.has_control {
        g.player.end_turn_queued = false;
        g.player.is_ending_turn = true;
    }
}

/// `movePosition(x, y)` (:2744-2752).
pub fn move_position(g: &mut Game, x: f32) {
    g.player.c.draw_x = x;
    // drawY, dialogX/Y, animX/Y, hitbox: display
}

/// `switchedStance()` (:2754-2766), from `ChangeStanceAction` after the stance changed
/// (J:actions/watcher/ChangeStanceAction.java:57): `c.switchedStance()` for every card of the
/// hand, the discard pile and the draw pile, in that order. No card class overrides the method
/// (J:cards/AbstractCard.java:930-931 is empty), so the three loops move nothing today.
pub fn switched_stance(g: &mut Game) {
    for pile in [
        card_group::Pile::Hand,
        card_group::Pile::Discard,
        card_group::Pile::Draw,
    ] {
        let mut i = 0;
        while i < card_group::pile(g, pile).len() {
            let cme_len = card_group::pile(g, pile).len();
            let c = card_group::pile(g, pile)[i];
            abstract_card::switched_stance(g, c);
            i += 1;
            crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
        }
    }
}

/// The `player.update()` position of the room stage: `updateEscapeAnimation()` (:2681-2697).
/// The escape timer is not modelled: a Smoke Bomb escape pending at the pass boundary
/// finalises here if the boundary is a release point (R-ESCAPE, DESIGN §4.8).
pub fn update(g: &mut Game) {
    if g.release.point && g.release.player_escape_pending {
        g.release.finalising = true;
        crate::rooms::abstract_room::end_battle(g);
        g.release.finalising = false;
        g.player.c.flip_horizontal = false;
        g.player.c.is_escaping = false;
    }
}
