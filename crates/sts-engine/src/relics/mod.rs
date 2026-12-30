//! Java: com/megacrit/cardcrawl/relics/AbstractRelic.java — the relic object, the class trait
//! ([`RelicClass`]: one method per hook the ported call sites reach, whose default is the base
//! body), one dispatcher per hook, the acquisition paths (`instantObtain` in both forms,
//! `obtain`, `bossObtainLogic`) and the base `update()` whose fly-in completion runs `onEquip`
//! (R-RELIC, DESIGN §4.9).
//!
//! **Adding a class** is its file (`impl RelicClass for …`), its `pub mod` line and its line in
//! [`relic_classes!`]'s list below; the list derives everything else (the [`RelicData`] variant,
//! [`is_implemented`], every dispatcher's arm, the declared fields and their dump).
//!
//! Relics are addressed by their index in `player.relics` (acquisition order, the Java hook
//! iteration order).

pub mod abacus;
pub mod akabeko;
pub mod anchor;
pub mod ancient_tea_set;
pub mod art_of_war;
pub mod astrolabe;
pub mod bag_of_marbles;
pub mod bag_of_preparation;
pub mod bird_faced_urn;
pub mod black_blood;
pub mod black_star;
pub mod blood_vial;
pub mod bloody_idol;
pub mod blue_candle;
pub mod boot;
pub mod bottled_flame;
pub mod bottled_lightning;
pub mod bottled_tornado;
pub mod brimstone;
pub mod bronze_scales;
pub mod burning_blood;
pub mod busted_crown;
pub mod calipers;
pub mod calling_bell;
pub mod captains_wheel;
pub mod cauldron;
pub mod centennial_puzzle;
pub mod ceramic_fish;
pub mod champions_belt;
pub mod charons_ashes;
pub mod chemical_x;
pub mod circlet;
pub mod cloak_clasp;
pub mod clockwork_souvenir;
pub mod coffee_dripper;
pub mod courier;
pub mod cracked_core;
pub mod cultist_mask;
pub mod cursed_key;
pub mod damaru;
pub mod darkstone_periapt;
pub mod data_disk;
pub mod dead_branch;
/// The relics' `onEquip` effects on the deck, the relics and the max HP (not a class).
pub mod deck_effect;
pub mod dollys_mirror;
pub mod dream_catcher;
pub mod du_vu_doll;
pub mod duality;
pub mod ectoplasm;
pub mod emotion_chip;
pub mod empty_cage;
pub mod enchiridion;
pub mod eternal_feather;
pub mod face_of_cleric;
pub mod fossilized_helix;
pub mod frozen_core;
pub mod frozen_egg2;
pub mod frozen_eye;
pub mod fusion_hammer;
pub mod gambling_chip;
pub mod ginger;
pub mod girya;
pub mod gold_plated_cables;
pub mod golden_eye;
pub mod golden_idol;
pub mod gremlin_horn;
pub mod gremlin_mask;
pub mod hand_drill;
pub mod happy_flower;
pub mod holy_water;
pub mod horn_cleat;
pub mod hovering_kite;
pub mod ice_cream;
pub mod incense_burner;
pub mod ink_bottle;
pub mod inserter;
pub mod juzu_bracelet;
pub mod kunai;
pub mod lantern;
pub mod letter_opener;
pub mod lizard_tail;
pub mod magic_flower;
pub mod mango;
pub mod mark_of_pain;
pub mod mark_of_the_bloom;
pub mod matryoshka;
pub mod maw_bank;
pub mod meal_ticket;
pub mod meat_on_the_bone;
pub mod medical_kit;
pub mod melange;
pub mod membership_card;
pub mod mercury_hourglass;
pub mod molten_egg2;
pub mod mummified_hand;
pub mod mutagenic_strength;
pub mod necronomicon;
pub mod neows_lament;
pub mod nilrys_codex;
pub mod ninja_scroll;
pub mod nloths_gift;
pub mod nloths_mask;
pub mod nuclear_battery;
pub mod nunchaku;
pub mod odd_mushroom;
pub mod oddly_smooth_stone;
pub mod old_coin;
pub mod omamori;
pub mod orange_pellets;
pub mod orichalcum;
pub mod ornamental_fan;
pub mod orrery;
pub mod pandoras_box;
pub mod pantograph;
pub mod paper_crane;
pub mod paper_frog;
pub mod peace_pipe;
pub mod pear;
pub mod pen_nib;
pub mod philosopher_stone;
pub mod pocketwatch;
pub mod potion_belt;
pub mod prayer_wheel;
pub mod preserved_insect;
pub mod prismatic_shard;
pub mod pure_water;
pub mod question_card;
pub mod red_circlet;
pub mod red_mask;
pub mod red_skull;
pub mod regal_pillow;
pub mod ring_of_the_serpent;
pub mod runic_capacitor;
pub mod runic_cube;
pub mod runic_dome;
pub mod runic_pyramid;
pub mod sacred_bark;
pub mod self_forming_clay;
pub mod shovel;
pub mod shuriken;
pub mod singing_bowl;
pub mod slavers_collar;
pub mod sling;
pub mod smiling_mask;
pub mod snake_ring;
pub mod snecko_eye;
pub mod snecko_skull;
pub mod sozu;
pub mod spirit_poop;
pub mod ssserpent_head;
pub mod stone_calendar;
pub mod strange_spoon;
pub mod strawberry;
pub mod strike_dummy;
pub mod sundial;
pub mod symbiotic_virus;
pub mod teardrop_locket;
pub mod the_specimen;
pub mod thread_and_needle;
pub mod tingsha;
pub mod tiny_chest;
pub mod tiny_house;
pub mod toolbox;
pub mod torii;
pub mod tough_bandages;
pub mod toxic_egg2;
pub mod toy_ornithopter;
pub mod tungsten_rod;
pub mod turnip;
pub mod twisted_funnel;
pub mod unceasing_top;
pub mod vajra;
pub mod velvet_choker;
pub mod violet_lotus;
pub mod waffle;
pub mod war_paint;
pub mod warped_tongs;
pub mod whetstone;
pub mod white_beast;
pub mod wing_boots;
pub mod wrist_blade;

use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{ClassInfo, DeckCard, JavaFields, NoFields};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::characters::abstract_player::{get_relic, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RelicTier;
use crate::generated::ids::{RelicId, StanceId};
use crate::inline_vec::InlineVec;
use crate::monsters::MonRef;

/// The relic classes' mutable Java statics (`private static boolean …`): one value per class,
/// shared by every copy of it, so they cannot live in a relic's [`RelicData`]. As with the action
/// manager's statics (DESIGN §2.1), each is a per-[`Game`] field here, starting at its class
/// initialiser (`false` for all of them). Only the class's own hooks read or write it; a hook
/// reaches it as `g.relic_statics.<field>`. The Ironclad scope has exactly these two classes with
/// mutable statics (`game-src-logic/…/relics/`; `AbstractRelic`'s `relicPage` and `offsetX` are
/// UI).
///
/// **Not in the canonical dump** (so not compared by lockstep directly), by choice
/// (canonical_state.md §9.3):
/// - dumping them means hand-written readers on both sides, as the action manager's statics have
///   (`am.turn` and the rest; the class-field reflection skips statics, and `configure` rejects
///   one), and a canonical-format change that moves every state hash;
/// - an oracle JVM keeps a static across episodes, but every read follows a reset in the same
///   combat whenever the relic is held (Orange Pellets: `atTurnStart` runs in the battle-start
///   block before any card is used, J:rooms/AbstractRoom.java:272; Centennial Puzzle:
///   `atPreBattle`, J:characters/AbstractPlayer.java:2217, and its read also needs
///   `phase == COMBAT`), and nothing reads them otherwise, so a fresh `false` here and the JVM's
///   left-over value never lead to different behaviour (the oracle also resets them per episode,
///   `Runs.resetCombatStatics`);
/// - a wrong value shows up in lockstep at once anyway: Orange Pellets queues
///   RelicAboveCreature + RemoveDebuffs on another card, Centennial Puzzle draws or does not.
///
/// **Snapshots:** since the dump leaves them out, anything that saves and restores a `Game` other
/// than by `Clone` (`snapshot(i)`/`restore(i)` of the privileged channel, DESIGN §7.6) must
/// carry `relic_statics` explicitly: the Orange Pellets flags are live in the middle of a turn.
/// The env's `hand_dmg` guard compares them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelicStatics {
    /// `OrangePellets.SKILL` (J:relics/OrangePellets.java:11).
    pub orange_pellets_skill: bool,
    /// `OrangePellets.POWER` (J:relics/OrangePellets.java:12).
    pub orange_pellets_power: bool,
    /// `OrangePellets.ATTACK` (J:relics/OrangePellets.java:13).
    pub orange_pellets_attack: bool,
    /// `CentennialPuzzle.usedThisCombat` (J:relics/CentennialPuzzle.java:11).
    pub centennial_puzzle_used_this_combat: bool,
}

/// Whether an `obtain()`/`spawnRelicAndObtain` relic's fly-in (and `onEquip`) has completed
/// (R-RELIC, DESIGN §4.9). Derived from `isDone`, the one field that records it
/// ([`Relic::equip`]), so the dump's `equip` and Q item 3 cannot disagree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipState {
    Done,
    Pending,
}

/// The logic fields of one `AbstractRelic` object (J:relics/AbstractRelic.java:57-101).
#[derive(Clone, Debug, PartialEq)]
pub struct Relic {
    pub id: RelicId,
    pub counter: i32,
    pub grayscale: bool,
    pub used_up: bool,
    /// `isDone`: the fly-in has completed (`instantObtain` sets it at once).
    pub is_done: bool,
    pub is_obtained: bool,
    /// `pulse` (J:relics/AbstractRelic.java:92, protected): `beginLongPulse()` sets it and
    /// `stopPulse()` clears it. Two classes read it in logic and write it here: Slaver's Collar
    /// (`onVictory`) and Emotion Chip (`atTurnStart`: "HP was lost since the last turn start",
    /// J:relics/EmotionChip.java:22-26, 30-36, 42); every other class's writes feed the glow only
    /// (`updateFlash`) and stay comments. The canonical relic record writes it for Emotion Chip
    /// alone, as a sparse key (canonical_state.md §9.3, `dump::relic_pulse_is_dumped`); lockstep
    /// sees Slaver's Collar's through `energyMaster`.
    pub pulse: bool,
    /// Not Java: the pass (`Game::passes`) in which `obtain()` started this relic's fly-in. R-RELIC
    /// completes the fly-in at the first `update()` call of a later pass ([`update`]); Java's lerp
    /// (`OBTAIN_SPEED`, `OBTAIN_THRESHOLD`, J:relics/AbstractRelic.java:325-343) depends on the
    /// resolution and the oracle snaps it (O10). Never dumped or compared.
    pub fly_in_pass: u64,
    /// The class's private fields.
    pub data: RelicData,
}

impl Relic {
    /// `RelicLibrary.getRelic(id).makeCopy()`: the constructed relic (counter from the jar dump).
    pub fn make_copy(id: RelicId) -> Relic {
        let data = new_data(id);
        // A class that is not `PORTED` gets the base's data ([`new_data`]'s fallback: a stub's
        // initialisers are `todo!`); the episode stops at the relic's acquisition.
        debug_assert!(
            data_matches(id, &data) || !is_implemented(id),
            "{id:?}: a class with fields must override `RelicClass::new_data` (got {data:?})"
        );
        Relic {
            id,
            counter: id.def().counter,
            grayscale: false,
            used_up: false,
            is_done: false,
            is_obtained: false,
            pulse: false,
            fly_in_pass: 0,
            data,
        }
    }

    /// R-RELIC's state: `Pending` exactly while `!isDone` (the dump's `equip`).
    pub fn equip(&self) -> EquipState {
        if self.is_done {
            EquipState::Done
        } else {
            EquipState::Pending
        }
    }
}

/// Implemented by [`relic_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `relic_classes!`",
    label = "add `RelicId::… => module::{Self}` to the list in relics/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One relic class: `AbstractRelic`'s overridable methods that have a ported call site (argument
/// `i` is the relic's index in `player.relics`). Each default is the base body
/// (J:relics/AbstractRelic.java: a no-op or an identity); a class overrides what its Java class
/// overrides. Private helpers are free functions of the class's module.
pub trait RelicClass: Registered {
    /// Content registration: whether the class and everything it creates (powers, cards,
    /// actions) is ported. Specs and masks refuse content whose class is not.
    const PORTED: bool;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`].
    type Fields: JavaFields;

    /// The private fields of a new relic object (the constructor's field initialisers): a class
    /// with fields must return its [`RelicData`] variant (`Relic::make_copy` checks it in debug
    /// builds).
    fn new_data() -> RelicData {
        RelicData::None
    }

    /// `onVictory()`.
    fn on_victory(_g: &mut Game, _i: usize) {}

    /// `onPlayCard(card, m)`.
    fn on_play_card(_g: &mut Game, _i: usize, _card: CardRef, _m: Option<MonRef>) {}

    /// `onUseCard(card, action)`: `action` is the `UseCardAction` under construction (its
    /// constructor runs the hooks, J:actions/utility/UseCardAction.java:37-41), whose
    /// `exhaustCard` and `target` a hook may read or write.
    fn on_use_card(_g: &mut Game, _i: usize, _card: CardRef, _action: &mut UseCardAction) {}

    /// `atDamageModify(damage, card)`.
    fn at_damage_modify(_g: &Game, _i: usize, damage: f32, _card: CardRef) -> f32 {
        damage
    }

    /// `onPlayerGainedBlock(float)` → int, widened back to float at the call site.
    fn on_player_gained_block(_g: &mut Game, _i: usize, block: f32) -> f32 {
        // `return MathUtils.floor(blockAmount)` (J:relics/AbstractRelic.java).
        crate::num::jfloor(block) as f32
    }

    /// `onPlayerHeal(healAmount)`.
    fn on_player_heal(_g: &mut Game, _i: usize, heal: i32) -> i32 {
        heal
    }

    /// `onNotBloodied()`.
    fn on_not_bloodied(_g: &mut Game, _i: usize) {}

    /// `onBloodied()`.
    fn on_bloodied(_g: &mut Game, _i: usize) {}

    /// `onBlockBroken(m)`.
    fn on_block_broken(_g: &mut Game, _i: usize, _m: MonRef) {}

    /// `onAttackToChangeDamage(info, damageAmount)`.
    fn on_attack_to_change_damage(_g: &mut Game, _i: usize, _info: &DamageInfo, d: i32) -> i32 {
        d
    }

    /// `onAttackedToChangeDamage(info, damageAmount)`.
    fn on_attacked_to_change_damage(_g: &mut Game, _i: usize, _info: &DamageInfo, d: i32) -> i32 {
        d
    }

    /// `onAttack(info, damageAmount, target)`.
    fn on_attack(_g: &mut Game, _i: usize, _info: &DamageInfo, _d: i32) {}

    /// `onAttacked(info, damageAmount)`.
    fn on_attacked(_g: &mut Game, _i: usize, _info: &DamageInfo, d: i32) -> i32 {
        d
    }

    /// `onLoseHpLast(damageAmount)`.
    fn on_lose_hp_last(_g: &mut Game, _i: usize, d: i32) -> i32 {
        d
    }

    /// `onLoseHp(damageAmount)`.
    fn on_lose_hp(_g: &mut Game, _i: usize, _d: i32) {}

    /// `wasHPLost(damageAmount)`.
    fn was_hp_lost(_g: &mut Game, _i: usize, _d: i32) {}

    /// `onMonsterDeath(m)`.
    fn on_monster_death(_g: &mut Game, _i: usize, _m: MonRef) {}

    /// `onSpawnMonster(monster)`: called by `SpawnMonsterAction` before the monster joins the
    /// room's list (it may still be pending).
    fn on_spawn_monster(_g: &mut Game, _i: usize, _m: MonRef) {}

    /// `onEnergyRecharge()`.
    fn on_energy_recharge(_g: &mut Game, _i: usize) {}

    /// `onDrawOrDiscard()`.
    fn on_draw_or_discard(_g: &mut Game, _i: usize) {}

    /// `onCardDraw(card)`.
    fn on_card_draw(_g: &mut Game, _i: usize, _card: CardRef) {}

    /// `onShuffle()`.
    fn on_shuffle(_g: &mut Game, _i: usize) {}

    /// `onRefreshHand()`.
    fn on_refresh_hand(_g: &mut Game, _i: usize) {}

    /// `UnceasingTop.disableUntilTurnEnds()`: not an `AbstractRelic` method. GameActionManager
    /// calls it on the relic `getRelic("Unceasing Top")` returns (J:actions/GameActionManager.java:
    /// 195-200), so only Unceasing Top overrides it.
    fn disable_until_turn_ends(_g: &mut Game, _i: usize) {}

    /// `SlaversCollar.beforeEnergyPrep()`: not an `AbstractRelic` method. `preBattlePrep` calls it
    /// on the relic `getRelic("SlaversCollar")` returns (J:characters/AbstractPlayer.java:1821-1823),
    /// so only Slaver's Collar overrides it.
    fn before_energy_prep(_g: &mut Game, _i: usize) {}

    /// `onEnterRoom(room)`.
    fn on_enter_room(_g: &mut Game, _i: usize) {}

    /// `justEnteredRoom(room)`.
    fn just_entered_room(_g: &mut Game, _i: usize) {}

    /// `atPreBattle()`.
    fn at_pre_battle(_g: &mut Game, _i: usize) {}

    /// `atBattleStartPreDraw()`.
    fn at_battle_start_pre_draw(_g: &mut Game, _i: usize) {}

    /// `atBattleStart()`.
    fn at_battle_start(_g: &mut Game, _i: usize) {}

    /// Not Java (the state reader): the anonymous action `atBattleStart` queues, new, for the relic
    /// at `i` (a class with one: Red Skull): a record of it names the relic's class alone.
    fn battle_start_action(_i: usize) -> Option<crate::actions::Action> {
        None
    }

    /// `atTurnStart()`.
    fn at_turn_start(_g: &mut Game, _i: usize) {}

    /// `atTurnStartPostDraw()`.
    fn at_turn_start_post_draw(_g: &mut Game, _i: usize) {}

    /// `onPlayerEndTurn()`.
    fn on_player_end_turn(_g: &mut Game, _i: usize) {}

    /// `canPlay(card)`.
    fn can_play(_g: &Game, _i: usize, _card: CardRef) -> bool {
        true
    }

    /// `onExhaust(card)`.
    fn on_exhaust(_g: &mut Game, _i: usize, _card: CardRef) {}

    /// `onManualDiscard()`.
    fn on_manual_discard(_g: &mut Game, _i: usize) {}

    /// `onTrigger()` (J:relics/AbstractRelic.java:616-617). Called on a named relic only:
    /// `AbstractPlayer.damage` (Lizard Tail), `AbstractRoom.endBattle` (Meat on the Bone).
    fn on_trigger(_g: &mut Game, _i: usize) {}

    /// `onTrigger(target)` (J:relics/AbstractRelic.java:619-620). Called on a named relic only:
    /// `ApplyPowerAction.update` (Champion Belt).
    fn on_trigger_target(_g: &mut Game, _i: usize, _target: Creature) {}

    /// `onUsePotion()`.
    fn on_use_potion(_g: &mut Game, _i: usize) {}

    // The scaffold copies a hook's signature into a stub that imports only its family's own
    // names, and its parameter rewrite mangles a `path::` (tools/scaffold/scaffold.py
    // `undoc_params`): the type's path is spelled out with spaces, which survive both and which
    // `cargo fmt` closes in the stub. Hence `rustfmt::skip` here.
    #[rustfmt::skip]
    /// `onChangeStance(prevStance, newStance)` (J:relics/AbstractRelic.java:1344-1345), from
    /// `ChangeStanceAction` for the player's relics, after the powers' and before the stance
    /// changes (J:actions/watcher/ChangeStanceAction.java:43-45). A stance object is its id
    /// (`stances`).
    fn on_change_stance(_g: &mut Game, _i: usize, _prev_stance: crate :: generated :: ids :: StanceId, _new_stance: crate :: generated :: ids :: StanceId) {}

    /// `onEquip()` (J:relics/AbstractRelic.java:507-508): run by the acquisition paths
    /// (`instantObtain`, the fly-in's completion in [`update`]).
    fn on_equip(_g: &mut Game, _i: usize) {}

    /// `onUnequip()` (:510-511): run by `loseRelic` (the Neow boss swap, track D).
    fn on_unequip(_g: &mut Game, _i: usize) {}

    /// `onPreviewObtainCard(c)` (:492-493): the eggs, on each reward card not upgraded by the
    /// act's `cardUpgradedChance` (`getRewardCards`).
    fn on_preview_obtain_card(_g: &mut Game, _i: usize, _c: CardRef) {}

    /// `onObtainCard(c)` (:495-496): at an obtain effect's completion, before the card enters the
    /// master deck.
    fn on_obtain_card(_g: &mut Game, _i: usize, _c: CardRef) {}

    /// `onGainGold()` (:498-499): after `player.gainGold`.
    fn on_gain_gold(_g: &mut Game, _i: usize) {}

    /// `onLoseGold()` (:501-502): after `player.loseGold`.
    fn on_lose_gold(_g: &mut Game, _i: usize) {}

    /// `onSpendGold()` (:504-505): `player.loseGold` in a shop (track S).
    fn on_spend_gold(_g: &mut Game, _i: usize) {}

    /// `onMasterDeckChange()` (:644-645): at an obtain effect's completion, after the card
    /// entered the master deck.
    fn on_master_deck_change(_g: &mut Game, _i: usize) {}

    /// `changeNumberOfCardsInReward(numberOfCards)` (:651-653), identity.
    fn change_number_of_cards_in_reward(_g: &mut Game, _i: usize, number_of_cards: i32) -> i32 {
        number_of_cards
    }

    /// `changeRareCardRewardChance(rareCardChance)` (:655-657), identity.
    fn change_rare_card_reward_chance(_g: &mut Game, _i: usize, rare_card_chance: i32) -> i32 {
        rare_card_chance
    }

    /// `changeUncommonCardRewardChance(uncommonCardChance)` (:659-661), identity.
    fn change_uncommon_card_reward_chance(
        _g: &mut Game,
        _i: usize,
        uncommon_card_chance: i32,
    ) -> i32 {
        uncommon_card_chance
    }

    /// `onChestOpen(bossChest)` (:635-636): before a chest's rewards are rolled.
    fn on_chest_open(_g: &mut Game, _i: usize, _boss_chest: bool) {}

    /// `onChestOpenAfter(bossChest)` (:638-639): after them, before the reward screen.
    fn on_chest_open_after(_g: &mut Game, _i: usize, _boss_chest: bool) {}

    /// `onRest()` (:580-581): the campfire's heal.
    fn on_rest(_g: &mut Game, _i: usize) {}

    /// `onSmith()` (:595-596): the campfire's upgrade grid opened.
    fn on_smith(_g: &mut Game, _i: usize) {}

    /// `onEnterRestRoom()` (:586-587).
    fn on_enter_rest_room(_g: &mut Game, _i: usize) {}

    /// `addCampfireOption(options)` (:572-573): the relic's own rest-site option (Girya's Lift,
    /// Shovel's Dig, Peace Pipe's Toke).
    fn add_campfire_option(
        _g: &Game,
        _i: usize,
        _options: &mut Vec<crate::ui::campfire::CampfireOption>,
    ) {
    }

    /// `canUseCampfireOption(option)` (:576-578): false vetoes the option (Coffee Dripper's Rest,
    /// Fusion Hammer's Smith, which also `updateUsability(false)`: text).
    fn can_use_campfire_option(
        _g: &Game,
        _i: usize,
        _option: &crate::ui::campfire::CampfireOption,
    ) -> bool {
        true
    }

    /// `canSpawn()` (:1337-1339), `true`. Called on the relic library's instance of a class, not
    /// on a held relic (`RelicLibrary.getRelic(key).canSpawn()` in the `return*RandomRelicKey`
    /// draws), so it takes no index: a class reads the dungeon (`floorNum`, `actNum`, the player's
    /// deck and relics, the room).
    fn can_spawn(_g: &Game) -> bool {
        true
    }

    /// `setCounter(counter)` (:302-304): `this.counter = counter`. Omamori overrides it
    /// (`usedUp` at 0).
    fn set_counter(g: &mut Game, i: usize, counter: i32) {
        g.player.relics[i].counter = counter;
    }

    /// The class's `update()` body after its `super.update()` call (SingingBowl.java:23-29,
    /// Astrolabe, Calling Bell, Empty Cage, the Bottled relics, Dolly's Mirror, Pandora's Box:
    /// the overlay-stage polls of DESIGN §4.9, track E). The base body's fly-in logic is
    /// [`update`], which calls this afterwards.
    fn update(_g: &mut Game, _i: usize) {}

    /// Not Java: the guard of the class's `update()` poll on `gridSelectScreen.selectedCards`
    /// (Astrolabe, the Bottled relics, Dolly's Mirror, Empty Cage): whether the poll would
    /// consume the selection as it stands. Each class's [`RelicClass::update`] tests it, and Q
    /// item 6 (`settle::q`) waits while it holds: the relics' polls run in the overlay stage of
    /// every pass, whatever the screen (J:dungeons/AbstractDungeon.java:2281,
    /// J:core/OverlayMenu.java:59-63).
    fn grid_poll_armed(_g: &Game, _i: usize) -> bool {
        false
    }

    /// Not Java: the master-deck card the class's fields hold by reference (a Bottled relic's
    /// `card`), as a [`DeckCard`]: the port's handle on Java's object, which stays live in the
    /// field after the card leaves the master deck ([`keep_removed_master_card`]) and across the
    /// combats that follow ([`clear_arena_keeping_held_cards`]). `None` for every class that holds no card.
    fn deck_card(_g: &Game, _i: usize) -> DeckCard {
        DeckCard::None
    }

    /// Not Java: writes the field [`RelicClass::deck_card`] reads (never called on a class
    /// whose `deck_card` is always `None`).
    fn set_deck_card(_g: &mut Game, _i: usize, _card: DeckCard) {
        unreachable!("set_deck_card on a relic that holds no card")
    }

    /// `Omamori.use()` (J:relics/Omamori.java:29-37): not an `AbstractRelic` method. The two
    /// obtain effects call it on `getRelic("Omamori")` when a curse is obtained while its counter
    /// is not 0 (J:vfx/FastCardObtainEffect.java:16-20; J:vfx/cardManip/ShowCardAndObtainEffect
    /// .java:23-28), so only Omamori overrides it.
    fn use_(_g: &mut Game, _i: usize) {}
}

/// `AbstractRelic` itself: the base bodies, the dispatchers' fallback for an id outside the
/// list. Since track E (M3) every generated `RelicId` has a class, so it serves a future id only.
pub struct Base;

impl Registered for Base {}

impl RelicClass for Base {
    const PORTED: bool = false;
    type Fields = NoFields;
}

/// The list of relic classes. From each line `RelicId::X => module::Class` it derives: a
/// compile-time check that `module::ID` is `RelicId::X`; [`Registered`] for the class; the [`RelicData`] variant `X` holding the class's fields, and
/// the class's accessors `Class::f(g, i)` and `Class::f_mut(g, i)`; the class's row in
/// [`CLASSES`] (so its declared fields are in `canonical_fields.json`) and its arms in
/// [`is_implemented`], [`dump_f`] and, through `relic_dispatch!`, in every dispatcher below.
macro_rules! relic_classes {
    ($( RelicId::$id:ident => $m:ident :: $t:ident ),* $(,)?) => {
        relic_classes! { @emit ($) $( $id [$m::$t] ($m) )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, RelicId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// The private fields of a relic object (canonical `f`): the variant of its class, or
        /// `None` for a class without fields ([`RelicClass::new_data`]).
        #[derive(Clone, Debug, PartialEq)]
        pub enum RelicData {
            None,
            $( $id(<$t as RelicClass>::Fields), )*
        }

        $(
            impl $t {
                /// This class's fields of the relic at `player.relics[i]`.
                #[allow(dead_code)]
                pub fn f(g: &Game, i: usize) -> &<$t as RelicClass>::Fields {
                    match &g.player.relics[i].data {
                        RelicData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " relic without its fields: {:?}"),
                            other
                        ),
                    }
                }

                /// This class's fields of the relic at `player.relics[i]`, to write.
                #[allow(dead_code)]
                pub fn f_mut(g: &mut Game, i: usize) -> &mut <$t as RelicClass>::Fields {
                    match &mut g.player.relics[i].data {
                        RelicData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " relic without its fields: {:?}"),
                            other
                        ),
                    }
                }
            }
        )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<RelicId>] = &[
            $( ClassInfo {
                id: RelicId::$id,
                ported: <$t as RelicClass>::PORTED,
                fields: <<$t as RelicClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether `id` has a class in the list, ported or not: whether `canonical_fields`
        /// declares its class ([`CLASSES`]). The dump writes `f: null` for an id without one, as
        /// the oracle does for a class the export does not list (canonical_state.md §13): a
        /// relic of another character before its class is registered.
        pub fn is_listed(id: RelicId) -> bool {
            match id {
                $( RelicId::$id => true, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// Whether the engine implements a relic class (content gate for specs): its
        /// [`RelicClass::PORTED`].
        pub fn is_implemented(id: RelicId) -> bool {
            match id {
                $( RelicId::$id => <$t as RelicClass>::PORTED, )*
                // Every generated `RelicId` has a class since track E (M3); the arm keeps a
                // future id without one compiling (the base bodies, not implemented).
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// The declared private fields of a relic class (none for a class outside the list).
        pub fn declared_fields(id: RelicId) -> &'static [crate::canonical::fields::FieldDecl] {
            match id {
                $( RelicId::$id => <<$t as RelicClass>::Fields as JavaFields>::DECLS, )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// The canonical `f` object of a relic's private fields.
        pub fn dump_f(d: &RelicData, cx: &DumpCx<'_>) -> Value {
            match d {
                RelicData::None => Value::obj::<&str>([]),
                $( RelicData::$id(f) => f.dump(cx), )*
            }
        }

        /// The private fields of a relic of class `id` from its canonical `f` object
        /// ([`JavaFields::load`]; the state reader, `crate::canonical::load`): the variant the
        /// class's constructor makes ([`new_data`]), `None` for a class without fields.
        pub fn load_f(
            id: RelicId,
            f: &Value,
            cx: &crate::canonical::load::LoadCx<'_>,
        ) -> Result<RelicData, crate::canonical::load::LoadError> {
            match new_data(id) {
                RelicData::None => Ok(RelicData::None),
                $( RelicData::$id(_) => Ok(RelicData::$id(
                    <<$t as RelicClass>::Fields as JavaFields>::load(f, cx)?,
                )), )*
            }
        }

        /// Changes every private field ([`JavaFields::perturb`]; for the env's
        /// non-interference tests).
        pub fn perturb_f(d: &mut RelicData) {
            match d {
                RelicData::None => {}
                $( RelicData::$id(f) => f.perturb(), )*
            }
        }

        /// Whether `d` is a value a relic of class `id` may hold: `None` for a class without
        /// fields (or outside the list), its own variant otherwise.
        pub fn data_matches(id: RelicId, d: &RelicData) -> bool {
            match d {
                RelicData::None => declared_fields(id).is_empty(),
                $( RelicData::$id(_) => id == RelicId::$id, )*
            }
        }

        /// `relic_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies for an id outside the list).
        macro_rules! relic_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( RelicId::$id => <$t as RelicClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as RelicClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

relic_classes! {
    RelicId::Akabeko => akabeko::Akabeko,
    RelicId::Anchor => anchor::Anchor,
    RelicId::AncientTeaSet => ancient_tea_set::AncientTeaSet,
    RelicId::ArtOfWar => art_of_war::ArtOfWar,
    RelicId::Astrolabe => astrolabe::Astrolabe,
    RelicId::BagOfMarbles => bag_of_marbles::BagOfMarbles,
    RelicId::BagOfPreparation => bag_of_preparation::BagOfPreparation,
    RelicId::BirdFacedUrn => bird_faced_urn::BirdFacedUrn,
    RelicId::BlackBlood => black_blood::BlackBlood,
    RelicId::BlackStar => black_star::BlackStar,
    RelicId::BloodVial => blood_vial::BloodVial,
    RelicId::BloodyIdol => bloody_idol::BloodyIdol,
    RelicId::BlueCandle => blue_candle::BlueCandle,
    RelicId::Boot => boot::Boot,
    RelicId::BottledFlame => bottled_flame::BottledFlame,
    RelicId::BottledLightning => bottled_lightning::BottledLightning,
    RelicId::BottledTornado => bottled_tornado::BottledTornado,
    RelicId::Brimstone => brimstone::Brimstone,
    RelicId::BronzeScales => bronze_scales::BronzeScales,
    RelicId::BurningBlood => burning_blood::BurningBlood,
    RelicId::BustedCrown => busted_crown::BustedCrown,
    RelicId::Cables => gold_plated_cables::GoldPlatedCables,
    RelicId::Calipers => calipers::Calipers,
    RelicId::CallingBell => calling_bell::CallingBell,
    RelicId::CaptainsWheel => captains_wheel::CaptainsWheel,
    RelicId::Cauldron => cauldron::Cauldron,
    RelicId::CentennialPuzzle => centennial_puzzle::CentennialPuzzle,
    RelicId::CeramicFish => ceramic_fish::CeramicFish,
    RelicId::ChampionBelt => champions_belt::ChampionsBelt,
    RelicId::CharonsAshes => charons_ashes::CharonsAshes,
    RelicId::ChemicalX => chemical_x::ChemicalX,
    RelicId::Circlet => circlet::Circlet,
    RelicId::CloakClasp => cloak_clasp::CloakClasp,
    RelicId::ClockworkSouvenir => clockwork_souvenir::ClockworkSouvenir,
    RelicId::CoffeeDripper => coffee_dripper::CoffeeDripper,
    RelicId::CrackedCore => cracked_core::CrackedCore,
    RelicId::CultistMask => cultist_mask::CultistMask,
    RelicId::CursedKey => cursed_key::CursedKey,
    RelicId::Damaru => damaru::Damaru,
    RelicId::DarkstonePeriapt => darkstone_periapt::DarkstonePeriapt,
    RelicId::DataDisk => data_disk::DataDisk,
    RelicId::DeadBranch => dead_branch::DeadBranch,
    RelicId::DollysMirror => dollys_mirror::DollysMirror,
    RelicId::DreamCatcher => dream_catcher::DreamCatcher,
    RelicId::DuVuDoll => du_vu_doll::DuVuDoll,
    RelicId::Ectoplasm => ectoplasm::Ectoplasm,
    RelicId::EmotionChip => emotion_chip::EmotionChip,
    RelicId::EmptyCage => empty_cage::EmptyCage,
    RelicId::Enchiridion => enchiridion::Enchiridion,
    RelicId::EternalFeather => eternal_feather::EternalFeather,
    RelicId::FaceOfCleric => face_of_cleric::FaceOfCleric,
    RelicId::FossilizedHelix => fossilized_helix::FossilizedHelix,
    RelicId::FrozenCore => frozen_core::FrozenCore,
    RelicId::FrozenEgg2 => frozen_egg2::FrozenEgg2,
    RelicId::FrozenEye => frozen_eye::FrozenEye,
    RelicId::FusionHammer => fusion_hammer::FusionHammer,
    RelicId::GamblingChip => gambling_chip::GamblingChip,
    RelicId::Ginger => ginger::Ginger,
    RelicId::Girya => girya::Girya,
    RelicId::GoldenEye => golden_eye::GoldenEye,
    RelicId::GoldenIdol => golden_idol::GoldenIdol,
    RelicId::GremlinHorn => gremlin_horn::GremlinHorn,
    RelicId::GremlinMask => gremlin_mask::GremlinMask,
    RelicId::HandDrill => hand_drill::HandDrill,
    RelicId::HappyFlower => happy_flower::HappyFlower,
    RelicId::HolyWater => holy_water::HolyWater,
    RelicId::HornCleat => horn_cleat::HornCleat,
    RelicId::HoveringKite => hovering_kite::HoveringKite,
    RelicId::IceCream => ice_cream::IceCream,
    RelicId::IncenseBurner => incense_burner::IncenseBurner,
    RelicId::InkBottle => ink_bottle::InkBottle,
    RelicId::Inserter => inserter::Inserter,
    RelicId::JuzuBracelet => juzu_bracelet::JuzuBracelet,
    RelicId::Kunai => kunai::Kunai,
    RelicId::Lantern => lantern::Lantern,
    RelicId::LeesWaffle => waffle::Waffle,
    RelicId::LetterOpener => letter_opener::LetterOpener,
    RelicId::LizardTail => lizard_tail::LizardTail,
    RelicId::MagicFlower => magic_flower::MagicFlower,
    RelicId::Mango => mango::Mango,
    RelicId::MarkOfPain => mark_of_pain::MarkOfPain,
    RelicId::MarkOfTheBloom => mark_of_the_bloom::MarkOfTheBloom,
    RelicId::Matryoshka => matryoshka::Matryoshka,
    RelicId::MawBank => maw_bank::MawBank,
    RelicId::MealTicket => meal_ticket::MealTicket,
    RelicId::MeatOnTheBone => meat_on_the_bone::MeatOnTheBone,
    RelicId::MedicalKit => medical_kit::MedicalKit,
    RelicId::Melange => melange::Melange,
    RelicId::MembershipCard => membership_card::MembershipCard,
    RelicId::MercuryHourglass => mercury_hourglass::MercuryHourglass,
    RelicId::MoltenEgg2 => molten_egg2::MoltenEgg2,
    RelicId::MummifiedHand => mummified_hand::MummifiedHand,
    RelicId::MutagenicStrength => mutagenic_strength::MutagenicStrength,
    RelicId::Necronomicon => necronomicon::Necronomicon,
    RelicId::NeowsBlessing => neows_lament::NeowsLament,
    RelicId::NilrysCodex => nilrys_codex::NilrysCodex,
    RelicId::NinjaScroll => ninja_scroll::NinjaScroll,
    RelicId::NlothsGift => nloths_gift::NlothsGift,
    RelicId::NlothsMask => nloths_mask::NlothsMask,
    RelicId::NuclearBattery => nuclear_battery::NuclearBattery,
    RelicId::Nunchaku => nunchaku::Nunchaku,
    RelicId::OddMushroom => odd_mushroom::OddMushroom,
    RelicId::OddlySmoothStone => oddly_smooth_stone::OddlySmoothStone,
    RelicId::OldCoin => old_coin::OldCoin,
    RelicId::Omamori => omamori::Omamori,
    RelicId::OrangePellets => orange_pellets::OrangePellets,
    RelicId::Orichalcum => orichalcum::Orichalcum,
    RelicId::OrnamentalFan => ornamental_fan::OrnamentalFan,
    RelicId::Orrery => orrery::Orrery,
    RelicId::PandorasBox => pandoras_box::PandorasBox,
    RelicId::Pantograph => pantograph::Pantograph,
    RelicId::PaperCrane => paper_crane::PaperCrane,
    RelicId::PaperFrog => paper_frog::PaperFrog,
    RelicId::PeacePipe => peace_pipe::PeacePipe,
    RelicId::Pear => pear::Pear,
    RelicId::PenNib => pen_nib::PenNib,
    RelicId::PhilosophersStone => philosopher_stone::PhilosopherStone,
    RelicId::Pocketwatch => pocketwatch::Pocketwatch,
    RelicId::PotionBelt => potion_belt::PotionBelt,
    RelicId::PrayerWheel => prayer_wheel::PrayerWheel,
    RelicId::PreservedInsect => preserved_insect::PreservedInsect,
    RelicId::PrismaticShard => prismatic_shard::PrismaticShard,
    RelicId::PureWater => pure_water::PureWater,
    RelicId::QuestionCard => question_card::QuestionCard,
    RelicId::RedCirclet => red_circlet::RedCirclet,
    RelicId::RedMask => red_mask::RedMask,
    RelicId::RedSkull => red_skull::RedSkull,
    RelicId::RegalPillow => regal_pillow::RegalPillow,
    RelicId::RingOfTheSerpent => ring_of_the_serpent::RingOfTheSerpent,
    RelicId::RingOfTheSnake => snake_ring::SnakeRing,
    RelicId::RunicCapacitor => runic_capacitor::RunicCapacitor,
    RelicId::RunicCube => runic_cube::RunicCube,
    RelicId::RunicDome => runic_dome::RunicDome,
    RelicId::RunicPyramid => runic_pyramid::RunicPyramid,
    RelicId::SacredBark => sacred_bark::SacredBark,
    RelicId::SelfFormingClay => self_forming_clay::SelfFormingClay,
    RelicId::Shovel => shovel::Shovel,
    RelicId::Shuriken => shuriken::Shuriken,
    RelicId::SingingBowl => singing_bowl::SingingBowl,
    RelicId::SlaversCollar => slavers_collar::SlaversCollar,
    RelicId::Sling => sling::Sling,
    RelicId::SmilingMask => smiling_mask::SmilingMask,
    RelicId::SnakeSkull => snecko_skull::SneckoSkull,
    RelicId::SneckoEye => snecko_eye::SneckoEye,
    RelicId::Sozu => sozu::Sozu,
    RelicId::SpiritPoop => spirit_poop::SpiritPoop,
    RelicId::SsserpentHead => ssserpent_head::SsserpentHead,
    RelicId::StoneCalendar => stone_calendar::StoneCalendar,
    RelicId::StrangeSpoon => strange_spoon::StrangeSpoon,
    RelicId::Strawberry => strawberry::Strawberry,
    RelicId::StrikeDummy => strike_dummy::StrikeDummy,
    RelicId::Sundial => sundial::Sundial,
    RelicId::SymbioticVirus => symbiotic_virus::SymbioticVirus,
    RelicId::TeardropLocket => teardrop_locket::TeardropLocket,
    RelicId::TheAbacus => abacus::Abacus,
    RelicId::TheCourier => courier::Courier,
    RelicId::TheSpecimen => the_specimen::TheSpecimen,
    RelicId::ThreadAndNeedle => thread_and_needle::ThreadAndNeedle,
    RelicId::Tingsha => tingsha::Tingsha,
    RelicId::TinyChest => tiny_chest::TinyChest,
    RelicId::TinyHouse => tiny_house::TinyHouse,
    RelicId::Toolbox => toolbox::Toolbox,
    RelicId::Torii => torii::Torii,
    RelicId::ToughBandages => tough_bandages::ToughBandages,
    RelicId::ToxicEgg2 => toxic_egg2::ToxicEgg2,
    RelicId::ToyOrnithopter => toy_ornithopter::ToyOrnithopter,
    RelicId::TungstenRod => tungsten_rod::TungstenRod,
    RelicId::Turnip => turnip::Turnip,
    RelicId::TwistedFunnel => twisted_funnel::TwistedFunnel,
    RelicId::UnceasingTop => unceasing_top::UnceasingTop,
    RelicId::Vajra => vajra::Vajra,
    RelicId::VelvetChoker => velvet_choker::VelvetChoker,
    RelicId::VioletLotus => violet_lotus::VioletLotus,
    RelicId::WarPaint => war_paint::WarPaint,
    RelicId::WarpedTongs => warped_tongs::WarpedTongs,
    RelicId::Whetstone => whetstone::Whetstone,
    RelicId::WhiteBeastStatue => white_beast::WhiteBeast,
    RelicId::WingedGreaves => wing_boots::WingBoots,
    RelicId::WristBlade => wrist_blade::WristBlade,
    RelicId::Yang => duality::Duality,
}

/// The private fields of a new relic object of class `id` ([`RelicClass::new_data`]).
///
/// Not Java: a class that is not `PORTED` answers with the base body ([`Base`]: no fields), as an
/// id without a class did before the multi-character stub pass; a stub's bodies are `todo!`.
/// This and [`can_spawn`] are the two dispatchers a pool draw calls on a relic nobody holds yet
/// (`returnRandomRelic`'s `canSpawn` and `makeCopy`), before the acquisition's
/// [`content_gate`] stops the episode on the unported class. An Ironclad's one unported class,
/// Prismatic Shard, overrides neither, so its answers are the same.
pub fn new_data(id: RelicId) -> RelicData {
    if !is_implemented(id) {
        return <Base as RelicClass>::new_data();
    }
    relic_dispatch!(id => new_data())
}

// ---------------------------------------------------------------------------------------------
// Hook dispatchers (argument `i` is the relic's index in `player.relics`): each calls the hook
// of the relic's class.

/// `onVictory()`.
pub fn on_victory(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_victory(g, i))
}

/// `onPlayCard(card, m)`.
pub fn on_play_card(g: &mut Game, i: usize, card: CardRef, m: Option<MonRef>) {
    relic_dispatch!(g.player.relics[i].id => on_play_card(g, i, card, m))
}

/// `onUseCard(card, action)`.
pub fn on_use_card(g: &mut Game, i: usize, card: CardRef, action: &mut UseCardAction) {
    relic_dispatch!(g.player.relics[i].id => on_use_card(g, i, card, action))
}

/// `atDamageModify(damage, card)`.
#[inline(always)]
pub fn at_damage_modify(g: &Game, i: usize, damage: f32, card: CardRef) -> f32 {
    relic_dispatch!(g.player.relics[i].id => at_damage_modify(g, i, damage, card))
}

/// `onPlayerGainedBlock(float)` → int, widened back to float at the call site.
pub fn on_player_gained_block(g: &mut Game, i: usize, block: f32) -> f32 {
    relic_dispatch!(g.player.relics[i].id => on_player_gained_block(g, i, block))
}

/// `onPlayerHeal(healAmount)`.
pub fn on_player_heal(g: &mut Game, i: usize, heal: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => on_player_heal(g, i, heal))
}

/// `onNotBloodied()`.
pub fn on_not_bloodied(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_not_bloodied(g, i))
}

/// `onBloodied()`.
pub fn on_bloodied(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_bloodied(g, i))
}

/// `onBlockBroken(m)`.
pub fn on_block_broken(g: &mut Game, i: usize, m: MonRef) {
    relic_dispatch!(g.player.relics[i].id => on_block_broken(g, i, m))
}

/// `onAttackToChangeDamage(info, damageAmount)`.
pub fn on_attack_to_change_damage(g: &mut Game, i: usize, info: &DamageInfo, d: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => on_attack_to_change_damage(g, i, info, d))
}

/// `onAttackedToChangeDamage(info, damageAmount)`.
pub fn on_attacked_to_change_damage(g: &mut Game, i: usize, info: &DamageInfo, d: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => on_attacked_to_change_damage(g, i, info, d))
}

/// `onAttack(info, damageAmount, target)`.
pub fn on_attack(g: &mut Game, i: usize, info: &DamageInfo, d: i32) {
    relic_dispatch!(g.player.relics[i].id => on_attack(g, i, info, d))
}

/// `onAttacked(info, damageAmount)`.
pub fn on_attacked(g: &mut Game, i: usize, info: &DamageInfo, d: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => on_attacked(g, i, info, d))
}

/// `onLoseHpLast(damageAmount)`.
pub fn on_lose_hp_last(g: &mut Game, i: usize, d: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => on_lose_hp_last(g, i, d))
}

/// `onLoseHp(damageAmount)`.
pub fn on_lose_hp(g: &mut Game, i: usize, d: i32) {
    relic_dispatch!(g.player.relics[i].id => on_lose_hp(g, i, d))
}

/// `wasHPLost(damageAmount)`.
pub fn was_hp_lost(g: &mut Game, i: usize, d: i32) {
    relic_dispatch!(g.player.relics[i].id => was_hp_lost(g, i, d))
}

/// `onMonsterDeath(m)`.
pub fn on_monster_death(g: &mut Game, i: usize, m: MonRef) {
    relic_dispatch!(g.player.relics[i].id => on_monster_death(g, i, m))
}

/// `onSpawnMonster(monster)`.
pub fn on_spawn_monster(g: &mut Game, i: usize, m: MonRef) {
    relic_dispatch!(g.player.relics[i].id => on_spawn_monster(g, i, m))
}

/// `onEnergyRecharge()`.
pub fn on_energy_recharge(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_energy_recharge(g, i))
}

/// `onDrawOrDiscard()`.
pub fn on_draw_or_discard(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_draw_or_discard(g, i))
}

/// `onCardDraw(card)`.
pub fn on_card_draw(g: &mut Game, i: usize, card: CardRef) {
    relic_dispatch!(g.player.relics[i].id => on_card_draw(g, i, card))
}

/// `onShuffle()`.
pub fn on_shuffle(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_shuffle(g, i))
}

/// `onRefreshHand()`.
pub fn on_refresh_hand(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_refresh_hand(g, i))
}

/// `UnceasingTop.disableUntilTurnEnds()` (see [`RelicClass::disable_until_turn_ends`]).
pub fn disable_until_turn_ends(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => disable_until_turn_ends(g, i))
}

/// `SlaversCollar.beforeEnergyPrep()` (see [`RelicClass::before_energy_prep`]).
pub fn before_energy_prep(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => before_energy_prep(g, i))
}

/// `onEnterRoom(room)`.
pub fn on_enter_room(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_enter_room(g, i))
}

/// `justEnteredRoom(room)`.
pub fn just_entered_room(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => just_entered_room(g, i))
}

/// `atPreBattle()`.
pub fn at_pre_battle(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => at_pre_battle(g, i))
}

/// `atBattleStartPreDraw()`.
pub fn at_battle_start_pre_draw(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => at_battle_start_pre_draw(g, i))
}

/// `atBattleStart()`.
pub fn at_battle_start(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => at_battle_start(g, i))
}

/// [`RelicClass::battle_start_action`] of the relic at `i`.
pub fn battle_start_action(g: &Game, i: usize) -> Option<crate::actions::Action> {
    relic_dispatch!(g.player.relics[i].id => battle_start_action(i))
}

/// `atTurnStart()`.
pub fn at_turn_start(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => at_turn_start(g, i))
}

/// `atTurnStartPostDraw()`.
pub fn at_turn_start_post_draw(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => at_turn_start_post_draw(g, i))
}

/// `onPlayerEndTurn()`.
pub fn on_player_end_turn(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_player_end_turn(g, i))
}

/// `canPlay(card)`.
pub fn can_play(g: &Game, i: usize, card: CardRef) -> bool {
    relic_dispatch!(g.player.relics[i].id => can_play(g, i, card))
}

/// `onExhaust(card)`.
pub fn on_exhaust(g: &mut Game, i: usize, card: CardRef) {
    relic_dispatch!(g.player.relics[i].id => on_exhaust(g, i, card))
}

/// `onManualDiscard()`.
pub fn on_manual_discard(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_manual_discard(g, i))
}

/// `onTrigger()`.
pub fn on_trigger(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_trigger(g, i))
}

/// `onTrigger(target)`.
pub fn on_trigger_target(g: &mut Game, i: usize, target: Creature) {
    relic_dispatch!(g.player.relics[i].id => on_trigger_target(g, i, target))
}

/// `onUsePotion()`.
pub fn on_use_potion(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_use_potion(g, i))
}

/// `onChangeStance(prevStance, newStance)`.
pub fn on_change_stance(g: &mut Game, i: usize, prev_stance: StanceId, new_stance: StanceId) {
    relic_dispatch!(g.player.relics[i].id => on_change_stance(g, i, prev_stance, new_stance))
}

/// `onEquip()`.
pub fn on_equip(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_equip(g, i))
}

/// `onUnequip()`.
pub fn on_unequip(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_unequip(g, i))
}

/// `onPreviewObtainCard(c)`.
pub fn on_preview_obtain_card(g: &mut Game, i: usize, c: CardRef) {
    relic_dispatch!(g.player.relics[i].id => on_preview_obtain_card(g, i, c))
}

/// `onObtainCard(c)`.
pub fn on_obtain_card(g: &mut Game, i: usize, c: CardRef) {
    relic_dispatch!(g.player.relics[i].id => on_obtain_card(g, i, c))
}

/// `onGainGold()`.
pub fn on_gain_gold(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_gain_gold(g, i))
}

/// `onLoseGold()`.
pub fn on_lose_gold(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_lose_gold(g, i))
}

/// `onSpendGold()`.
pub fn on_spend_gold(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_spend_gold(g, i))
}

/// `onChestOpen(bossChest)`.
pub fn on_chest_open(g: &mut Game, i: usize, boss_chest: bool) {
    relic_dispatch!(g.player.relics[i].id => on_chest_open(g, i, boss_chest))
}

/// `onChestOpenAfter(bossChest)`.
pub fn on_chest_open_after(g: &mut Game, i: usize, boss_chest: bool) {
    relic_dispatch!(g.player.relics[i].id => on_chest_open_after(g, i, boss_chest))
}

/// `onRest()`.
pub fn on_rest(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_rest(g, i))
}

/// `onSmith()`.
pub fn on_smith(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_smith(g, i))
}

/// `onEnterRestRoom()`.
pub fn on_enter_rest_room(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_enter_rest_room(g, i))
}

/// `onMasterDeckChange()`.
pub fn on_master_deck_change(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => on_master_deck_change(g, i))
}

/// `changeNumberOfCardsInReward(numberOfCards)`.
pub fn change_number_of_cards_in_reward(g: &mut Game, i: usize, n: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => change_number_of_cards_in_reward(g, i, n))
}

/// `changeRareCardRewardChance(rareCardChance)`.
pub fn change_rare_card_reward_chance(g: &mut Game, i: usize, c: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => change_rare_card_reward_chance(g, i, c))
}

/// `changeUncommonCardRewardChance(uncommonCardChance)`.
pub fn change_uncommon_card_reward_chance(g: &mut Game, i: usize, c: i32) -> i32 {
    relic_dispatch!(g.player.relics[i].id => change_uncommon_card_reward_chance(g, i, c))
}

/// `addCampfireOption(options)`.
pub fn add_campfire_option(
    g: &Game,
    i: usize,
    options: &mut Vec<crate::ui::campfire::CampfireOption>,
) {
    relic_dispatch!(g.player.relics[i].id => add_campfire_option(g, i, options))
}

/// `canUseCampfireOption(option)`.
pub fn can_use_campfire_option(
    g: &Game,
    i: usize,
    option: &crate::ui::campfire::CampfireOption,
) -> bool {
    relic_dispatch!(g.player.relics[i].id => can_use_campfire_option(g, i, option))
}

/// `RelicLibrary.getRelic(id).canSpawn()`: the class's `canSpawn()`, on no held relic. Not Java:
/// the base body for a class that is not `PORTED` (see [`new_data`]).
pub fn can_spawn(g: &Game, id: RelicId) -> bool {
    if !is_implemented(id) {
        return <Base as RelicClass>::can_spawn(g);
    }
    relic_dispatch!(id => can_spawn(g))
}

/// `setCounter(counter)`.
pub fn set_counter(g: &mut Game, i: usize, counter: i32) {
    relic_dispatch!(g.player.relics[i].id => set_counter(g, i, counter))
}

/// `Omamori.use()` (see [`RelicClass::use_`]).
pub fn use_(g: &mut Game, i: usize) {
    relic_dispatch!(g.player.relics[i].id => use_(g, i))
}

// ---------------------------------------------------------------------------------------------
// Acquisition (J:relics/AbstractRelic.java:210-284, 405-420) and the fly-in (:306-358).

/// `instantObtain()` (:245-269), the reward claim's path: a duplicate Circlet increments the held
/// one's counter (`flash`: display); otherwise `isDone = isObtained = true`, the relic joins
/// `player.relics` and `onEquip()` runs at once. `playLandingSFX`, the positions, `flash`,
/// `relicTip`, `markRelicAsSeen` and `adjustRelicHbs` are display and profile.
/// The content gate of every relic acquisition (notes/archive/m3.review.md item 16, D): a relic whose
/// class is not `PORTED` stops the episode `Unimplemented` as it would enter `player.relics`
/// (the standing rule for unported content, DESIGN §7.8): the fly-in (`obtain`:
/// `spawnRelicAndObtain`, `bossObtainLogic`), the reward claim (`instantObtain()`) and the shop's
/// and boss swaps' `instantObtain(p, slot, true)`. A mask excludes such relics from the pools
/// (`relicsToRemoveOnStart`), so only an event's fixed handout reaches it, except Prismatic Shard,
/// which `ContentMask::implemented()` and exact content both keep in the shop pool: the shop
/// offers it but its purchase is never legal (R-SHARD, `shop_screen::never_bought`), so no path
/// reaches the gate with it; under a mask that leaves another unported relic in, or a future
/// unported one under exact content, a pool draw can, and the reward item is listed (and dumped)
/// until the claim stops. The
/// SetupOp's `instantObtain(p, slot, false)` is not gated: `CombatSpec::validate` refuses the
/// spec, and the tests of the reward hooks hold track E's stubs through it. `false` when the
/// episode stopped: the caller returns without adding the relic.
pub fn content_gate(g: &mut Game, id: RelicId) -> bool {
    if is_implemented(id) {
        true
    } else {
        crate::content_missing(g, id.java_id());
        false
    }
}

pub fn instant_obtain(g: &mut Game, relic: Relic) {
    if !content_gate(g, relic.id) {
        return;
    }
    if relic.id == RelicId::Circlet && has_relic(g, RelicId::Circlet) {
        let circ = get_relic(g, RelicId::Circlet).expect("hasRelic");
        g.player.relics[circ].counter = g.player.relics[circ].counter.wrapping_add(1);
    } else {
        let mut r = relic;
        r.is_done = true;
        r.is_obtained = true;
        g.player.relics.push(r);
        let i = g.player.relics.len() - 1;
        on_equip(g, i);
    }
}

/// `instantObtain(p, slot, callOnEquip)` (:210-243): the shop's (`true`, track S), the boss
/// chest's starter swaps (`true`, track B) and the save load's / our CombatSpec's (`false`,
/// `spec::start_combat_in`, which sets the fields itself). A duplicate Circlet increments the
/// held one's counter and the new object is dropped (`discarded`); otherwise `isDone =
/// isObtained = true`, the relic is set at `slot` (appended when `slot >= relics.size()`) and
/// `onEquip()` runs when `callOnEquip`.
pub fn instant_obtain_at(g: &mut Game, relic: Relic, slot: usize, call_on_equip: bool) {
    if call_on_equip && !content_gate(g, relic.id) {
        return;
    }
    if relic.id == RelicId::Circlet && has_relic(g, RelicId::Circlet) {
        let circ = get_relic(g, RelicId::Circlet).expect("hasRelic");
        g.player.relics[circ].counter = g.player.relics[circ].counter.wrapping_add(1);
        // this.isDone = true; isObtained = true; discarded = true: the dropped object's state
    } else {
        let mut r = relic;
        r.is_done = true;
        r.is_obtained = true;
        if slot >= g.player.relics.len() {
            g.player.relics.push(r);
        } else {
            g.player.relics[slot] = r;
        }
        if call_on_equip {
            on_equip(g, slot);
        }
        // getUpdatedDescription, adjustRelicHbs: display
    }
}

/// `obtain()` (:271-284), the fly-in path: a duplicate Circlet increments the held one's
/// counter and nothing is added (`None`); otherwise the relic joins `player.relics` with
/// `isDone` false (its `onEquip` runs when the fly-in completes, R-RELIC) and its index is
/// returned. `isObtained` is left to the caller (`bossObtainLogic`, `spawnRelicAndObtain`).
/// `relicTip` and `markRelicAsSeen` are UI and profile.
pub fn obtain(g: &mut Game, relic: Relic) -> Option<usize> {
    if !content_gate(g, relic.id) {
        return None;
    }
    if relic.id == RelicId::Circlet && has_relic(g, RelicId::Circlet) {
        let circ = get_relic(g, RelicId::Circlet).expect("hasRelic");
        g.player.relics[circ].counter = g.player.relics[circ].counter.wrapping_add(1);
        None
    } else {
        let mut r = relic;
        r.is_done = false;
        r.fly_in_pass = g.passes;
        g.player.relics.push(r);
        Some(g.player.relics.len() - 1)
    }
}

/// `bossObtainLogic()` (:409-420): every boss relic but the four starter swaps (Holy Water,
/// Black Blood, Ring of the Serpent, Frozen Core: the boss relic screen `instantObtain`s them)
/// goes through `obtain()`, then `isObtained = true` (`f_effect`: display). `None` when the relic
/// was not added (a swap relic, or a duplicate Circlet).
pub fn boss_obtain_logic(g: &mut Game, relic: Relic) -> Option<usize> {
    // J:relics/AbstractRelic.java:410-413: the four starter swaps (one per class's boss pool).
    if crate::screens::boss_relic_select_screen::is_starter_swap(relic.id) {
        return None;
    }
    let idx = obtain(g, relic)?;
    g.player.relics[idx].is_obtained = true;
    Some(idx)
}

/// The base `update()` (:306-358) of `player.relics[i]`, then the class's own body
/// ([`RelicClass::update`]). `updateFlash`, the glow, the hover scale, `adjustRelicHbs`,
/// `hb.move` and `updateRelicPopupClick` are display. The fly-in: an `isObtained && !isDone`
/// relic reaches its slot at the first `update()` of a pass after the one its `obtain()` ran in
/// (R-RELIC, DESIGN §4.9; the oracle's O10 snaps the lerp), and then `isDone = true`, a boss
/// relic landing in the boss treasure room shows Proceed (track B's room), and `onEquip()`.
pub fn update(g: &mut Game, i: usize) {
    let r = &g.player.relics[i];
    if !r.is_done && r.is_obtained && g.passes > r.fly_in_pass {
        g.player.relics[i].is_done = true;
        // topPanel.adjustRelicHbs(), hb.move: display
        if g.player.relics[i].id.def().tier == RelicTier::Boss
            && g.room.class == crate::rooms::RoomClass::TreasureRoomBoss
        {
            // `AbstractDungeon.getCurrRoom() instanceof TreasureRoomBoss` →
            // `overlayMenu.proceedButton.show()` (:352-354).
            crate::ui::proceed_button::show(g);
        }
        on_equip(g, i);
    }
    relic_dispatch!(g.player.relics[i].id => update(g, i))
}

/// Whether `player.relics[i]`'s `update()` poll would consume the grid selection as it stands
/// ([`RelicClass::grid_poll_armed`]).
pub fn grid_poll_armed(g: &Game, i: usize) -> bool {
    relic_dispatch!(g.player.relics[i].id => grid_poll_armed(g, i))
}

/// The master-deck card `player.relics[i]`'s fields hold ([`RelicClass::deck_card`]).
pub fn deck_card(g: &Game, i: usize) -> DeckCard {
    relic_dispatch!(g.player.relics[i].id => deck_card(g, i))
}

fn set_deck_card(g: &mut Game, i: usize, card: DeckCard) {
    relic_dispatch!(g.player.relics[i].id => set_deck_card(g, i, card))
}

/// Not Java's method, the save loader's step for one bottle (J:core/CardCrawlGame.java:992-1043;
/// a CombatSpec's relic `card`, protocol.md §4.5): master-deck card `k` gets the `inBottle*` flag
/// of relic `i`'s class and becomes its `card` (the deck card itself, `DeckCard::Master`).
/// `cardSelected` keeps the constructor's `true`. Panics on a relic that holds no card.
pub fn bottle_master_card(g: &mut Game, i: usize, k: usize) {
    let c = &mut g.player.master_deck[k];
    match g.player.relics[i].id {
        RelicId::BottledFlame => c.in_bottle_flame = true,
        RelicId::BottledLightning => c.in_bottle_lightning = true,
        RelicId::BottledTornado => c.in_bottle_tornado = true,
        other => panic!("{other:?} holds no bottled card"),
    }
    let uid = c.uid;
    set_deck_card(g, i, DeckCard::Master(uid));
}

/// Not Java: `card` just left the master deck (`CardGroup.removeCard`, J:cards/CardGroup.java:
/// 176-185, or a `group.remove`/iterator removal: Pandora's Box, Necronomicon). Java's object
/// lives on in every relic field that holds it: a Bottled relic's `card` is never cleared
/// (J:relics/BottledFlame.java:13-14, 64-77; BottledLightning, BottledTornado alike), so the
/// relic keeps the removed card with its `inBottle*` flag, and the canonical traversal reaches it
/// at step 8 (canonical_state.md §5.1). The value moves into the arena once, shared by every
/// holder (`DeckCard::Held`), and the handle is returned so that a caller that keeps the card
/// too (an event's field: We Meet Again's `cardOption`, Bonfire's `offeredCard`) shares it, as
/// Java's fields share the one object (`None`: no relic held it). Nothing reads the card for
/// play afterwards: `initializeDeck` reads the flags of the master deck's copies only
/// (J:cards/CardGroup.java:980-1009).
pub fn keep_removed_master_card(g: &mut Game, card: &Card) -> Option<CardRef> {
    let mut held = None;
    for i in 0..g.player.relics.len() {
        if deck_card(g, i) == DeckCard::Master(card.uid) {
            let c = *held.get_or_insert_with(|| g.cards.push(card.clone()));
            set_deck_card(g, i, DeckCard::Held(c));
        }
    }
    held
}

/// The most relics that hold a removed card at once without spilling to the heap: one per class
/// that holds one (the three Bottled relics).
const HELD_INLINE: usize = 4;

/// Not Java: `preBattlePrep`'s arena clear (DESIGN §2.2: the arena holds one combat's card
/// objects), keeping the removed cards the relics hold (`DeckCard::Held`), which Java's relics
/// keep across combats: each becomes one of the new arena's first cards and every relic that
/// held it points at its one new handle (one copy per handle, so per `uid`: holders share one
/// handle, [`keep_removed_master_card`]). No allocation (the handles inline, the cards moved in
/// place by [`crate::cards::CardArena::clear_keeping`]).
pub fn clear_arena_keeping_held_cards(g: &mut Game) {
    // (relic index, handle) per holder, in relic order, and the distinct handles.
    let mut holders: InlineVec<(usize, CardRef), HELD_INLINE> = InlineVec::new();
    let mut keep: InlineVec<CardRef, HELD_INLINE> = InlineVec::new();
    for i in 0..g.player.relics.len() {
        if let Some(c) = deck_card(g, i).held() {
            holders.push((i, c));
            if !keep.contains(&c) {
                keep.push(c);
            }
        }
    }
    let old: InlineVec<CardRef, HELD_INLINE> = keep.clone();
    g.cards.clear_keeping(keep.as_mut_slice());
    for &(i, c) in holders.iter() {
        let k = old.iter().position(|&o| o == c).expect("a kept handle");
        set_deck_card(g, i, DeckCard::Held(keep[k]));
    }
}
