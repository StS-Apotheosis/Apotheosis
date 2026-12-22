//! `PublicView`: the read-only facade through which the observation encoder sees a
//! `sts_engine::Game` (DESIGN §7.4 "Public-only by construction"). It shows what the real game's
//! screen shows and nothing else:
//!
//! - no RNG state or counters, no seed; the run's history-determined counters only (schema 1.11:
//!   the `?` room's running chances, `cardBlizzRandomizer`, `blizzardPotionMod`), which the
//!   player can reconstruct from the `?` outcomes, the reward cards' rarities and the potion drops
//!   seen ([`PublicView::event_chances_per_mille`]);
//! - **no draw order**: the draw, discard and exhaust piles come out only as sorted multisets
//!   ([`PileView::sorted_keys`]); only the hand (and cards in play) keep their order, and the
//!   draw-pile cards whose position the player saw ([`PublicView::for_each_known_draw`]: the
//!   engine's public-knowledge tracker, `sts_engine::know`, or the whole pile under Frozen Eye),
//!   which the draw pile's multiset leaves out;
//! - no `move`/`nextMove` or AI fields: a monster shows its **displayed** intent, masked where
//!   the UI draws none (J:monsters/AbstractMonster.java:782-792), the moves it has executed, and
//!   only the AI history on the whitelist ([`monster_aux`]) and, since schema 1.24, a thief's
//!   escrow, the gold the player saw it take ([`monster_escrow`]);
//! - no private power fields except the whitelisted `justApplied` ([`power_just_applied`]),
//!   the tooltip's second number ([`power_amount2`]) and the card a power holds
//!   ([`power_card`]); no private relic fields except the whitelisted ones ([`relic_aux`],
//!   [`relic_public_aux`]) and, since schema 2.2, Orange Pellets' three class statics as "still
//!   needed this turn" ([`relic_need`]: a function of the cards the player watched being used);
//! - no card `uid`/`uuid`, no handles (`CardRef`, `PowerRef`, `MonRef` values), which correlate
//!   with creation order;
//! - at a select screen (v1.1): what the screen shows ([`SelectPublic`]: who opened it, what for,
//!   the pick counts), the hand select's picks in pick order, the cards the select's action holds
//!   out of their pile ([`PublicView::for_each_set_aside`]), and a grid's cards as a sorted
//!   multiset with their picked flags ([`GridView::sorted_entries`]; the grid index each entry
//!   carries is for the mask's pick resolution, DESIGN §7.3, never for the tables). One grid is
//!   not a multiset (schema 2.0): the Scry grid shows the draw pile's top cards in pile order,
//!   so each of its cards comes out with its offset from the top ([`GridView::sorted_entries`]);
//! - **the other characters' public state** (schema 2.0): the class played
//!   ([`PublicView::player_class`]), the stance ([`PublicView::stance`]), the orb slots with the
//!   two numbers drawn on each orb ([`PublicView::orbs`]), and the counters the cards' texts
//!   print ([`PublicView::last_card_type`], [`PublicView::mantra_gained`],
//!   [`PublicView::frost_channeled`], [`PublicView::lightning_channeled`]). Never: an orb's
//!   random target, the per-turn channel counts, the Plasma and Dark counts, the stances entered
//!   (no text prints them), `masterMaxOrbs`;
//!
//! - **Out of combat** (the act episodes, schema 1.8; DESIGN §6, §7.4): the master deck as a
//!   sorted multiset ([`DeckView`]), a deck grid's cards likewise ([`GridView`] over
//!   `deck_target`), the offered cards of a card reward and of a reward screen's card items
//!   (public by decision: the player can look at them for free), the decision's options
//!   ([`PublicView::for_each_option`]: the map's clickable nodes, the reward items with their
//!   gold, relic or potion, the campfire's usable options, the boss relics, the chest, the Singing
//!   Bowl, an event's or Neow's buttons with their labels, numbers and the entity their text
//!   names, Match and Keep's board with the cards the player has seen), the whole map
//!   ([`PublicView::for_each_map_node`]: the real game shows every node, the path taken and the
//!   boss), the act's boss (the map's boss icon), the room's event and its page, the purge cost,
//!   and a relic-opened deck grid's relic. Never: the monster, elite and boss
//!   lists past the head, the relic pools, the event lists, the chest's pre-rolled reward, the `?`
//!   rolls, an event's private fields beyond what its buttons show, a face-down board card the
//!   player has not seen, any RNG stream.
//! - **The final act** (schema 1.16, behind the run's `final_act`): whether it is available and
//!   the keys held ([`PublicView::final_act`]: the top panel's key slots), the burning elite's
//!   node (EMERALD on the map: the flames), a chest's key-pair link (a REWARD row's partner), the
//!   Corrupt Heart's buff count ([`monster_aux`]), the player's facing while Surrounded
//!   ([`PublicView::facing_left`]) and TheEnding's map. Never the burning elite's buff before its
//!   fight (drawn on `mapRng` at the fight's start, then shown as the monster's powers or HP).
//!
//! - **the refreshed card values** (schema 2.0, the stale-values fix): the hand shows the values
//!   its cards' class's `applyPowers` gives now ([`PublicView::with_refreshed`],
//!   [`super::refresh`]), not the fields the game cached at its last refresh; the cards in play
//!   keep theirs (their play's values against its target); the piles' rows show the state
//!   writers' written field refreshed (`refresh::pile_field`), the rest their cache.
//!
//! The encoder ([`super::encode`]) is written against this module only. `hand_dmg` and the
//! refreshed card values are the observation inputs computed on `&mut Game` (DESIGN §7.5,
//! [`super::StsGame`]).

use std::sync::{Arc, Weak};

use sts_engine::Game;
use sts_engine::actions::Action;
use sts_engine::actions::utility::scry_action::ScryOpener;
use sts_engine::cards::card_group::Pile;
use sts_engine::cards::{Card, CardRef};
use sts_engine::creature::{Creature, has_power};
use sts_engine::events::{self, EventData, Named, OptionRow};
use sts_engine::game::Stop;
use sts_engine::generated::enums::{
    CardType, CurrentScreen, Intent, NeowRewardDrawback, NeowRewardType, PlayerClass, PowerType,
    RoomPhase,
};
use sts_engine::generated::ids::{
    CardId, EncounterId, EventId, MonsterId, OrbId, PotionId, PowerId, RelicId, StanceId,
};
use sts_engine::generated::monsters::MoveId;
use sts_engine::map::{BOSS_NODE, MAP_HEIGHT, MAP_WIDTH, MapRoomNode, winged_is_connected_to};
use sts_engine::monsters::{Monster, MonsterAi};
use sts_engine::powers::PowerData;
use sts_engine::relics::{Relic, RelicData, RelicStatics};
use sts_engine::rewards::chests::ChestKind;
use sts_engine::rewards::reward_item::RewardType;
use sts_engine::rooms::RoomClass;
use sts_engine::screens::dungeon_map_screen::{self, MapClick};
use sts_engine::settle::DecisionKind as EngineKind;
use sts_engine::ui::campfire::CampfireOptionKind;

use super::refresh::{Refreshed, Vals};
use crate::layout::MAX_MONSTERS;
use crate::schema::{Loc, MAP_COLS, MAP_ROWS, SelectPurpose, mp};

/// The public fields of one card object (no identity, no position).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardPublic {
    pub id: CardId,
    pub card_type: CardType,
    pub upgrades: i32,
    pub cost: i32,
    pub cost_for_turn: i32,
    pub base_damage: i32,
    pub damage: i32,
    pub base_block: i32,
    pub block: i32,
    pub magic: i32,
    pub misc: i32,
    pub cost_modified: bool,
    pub cost_modified_for_turn: bool,
    pub free_to_play_once: bool,
    pub ethereal: bool,
    pub exhaust: bool,
    pub retain: bool,
    pub innate: bool,
    pub bottled: bool,
}

impl CardPublic {
    /// The card with `v`'s `[base_damage, damage, base_block, block, magic]` ([`super::refresh`])
    /// when there is one.
    fn refreshed(mut self, v: Option<&Vals>) -> CardPublic {
        if let Some(&[base_damage, damage, base_block, block, magic]) = v {
            self.base_damage = base_damage;
            self.damage = damage;
            self.base_block = base_block;
            self.block = block;
            self.magic = magic;
        }
        self
    }

    fn of(c: &Card) -> CardPublic {
        CardPublic {
            id: c.id,
            card_type: c.card_type(),
            upgrades: c.times_upgraded,
            cost: c.cost,
            cost_for_turn: c.cost_for_turn,
            base_damage: c.base_damage,
            damage: c.damage,
            base_block: c.base_block,
            block: c.block,
            magic: c.magic,
            misc: c.misc,
            cost_modified: c.is_cost_modified,
            cost_modified_for_turn: c.is_cost_modified_for_turn,
            free_to_play_once: c.free_to_play_once,
            ethereal: c.is_ethereal,
            exhaust: c.exhaust,
            retain: c.retain || c.self_retain,
            innate: c.is_innate,
            bottled: c.in_bottle_flame || c.in_bottle_lightning || c.in_bottle_tornado,
        }
    }
}

/// The cards of a pile that [`PileView::sorted_keys`] leaves out, because the view shows them
/// with their position ([`PublicView::for_each_known_draw`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    None,
    /// The draw pile's tracked cards (`g.know.draw`).
    KnownDraw,
    /// Every card (the draw pile under Frozen Eye).
    All,
}

/// A hidden-order pile: only its size and its sorted multiset of card keys are public.
#[derive(Clone, Copy)]
pub struct PileView<'a> {
    g: &'a Game,
    cards: &'a [sts_engine::cards::CardRef],
    shown: Shown,
    /// The shown values of `cards`, in their order ([`super::refresh::pile_shown`]); empty: the
    /// cached fields.
    fresh: &'a [Vals],
}

impl PileView<'_> {
    /// The pile's size (all its cards, the ones shown with their position included).
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// The pile as a multiset: `buf` (cleared first) gets `key(card)` for every card whose
    /// position is not public, sorted, so the pile order never leaves this call. `key` must be a
    /// pure function of the card.
    pub fn sorted_keys<K: Ord>(&self, buf: &mut Vec<K>, key: impl Fn(&CardPublic) -> K) {
        buf.clear();
        if self.shown == Shown::All {
            return;
        }
        for (i, &c) in self.cards.iter().enumerate() {
            if self.shown == Shown::KnownDraw && self.g.know.draw.is_known(c) {
                continue;
            }
            buf.push(key(
                &CardPublic::of(&self.g.cards[c]).refreshed(self.fresh.get(i))
            ));
        }
        buf.sort_unstable();
    }
}

/// A power as its tooltip shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerPublic {
    pub id: PowerId,
    pub amount: i32,
    /// The whitelisted second number of the tooltip ([`power_amount2`]).
    pub amount2: i32,
    /// The whitelisted `justApplied` ([`power_just_applied`]).
    pub just_applied: bool,
    /// The power object's own `type`: per instance, since negative Strength is a DEBUFF.
    pub power_type: PowerType,
    /// The card the power holds: its id and upgrades (schema 1.13), its raw cost and free flag
    /// (schema 2.3) ([`power_card`]).
    pub card: Option<HeldCard>,
}

/// The card a power holds, as its row shows it ([`power_card`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldCard {
    pub id: CardId,
    pub upgrades: i32,
    /// The card object's raw `cost` (schema 2.3, `powers.card_cost`): `cards.cost`'s value for
    /// a card row (X-cost -1, unplayable -2, a changed cost as changed).
    pub cost: i32,
    /// Its `freeToPlayOnce` (schema 2.3, `powers.card_free_to_play_once`), as
    /// `cards_b.free_to_play_once`.
    pub free_to_play_once: bool,
}

/// The public `justApplied` of a power (M1 plan Decision 11). Vulnerable, Weak and Frail show
/// it: whether the power ticks down at the next end of round follows from when it was applied,
/// which the player saw. Every other private power field is hidden: Ritual's `skipFirst` and
/// `onPlayer`, and CurlUp's `triggered`.
///
/// Hidden is the default: a class the match does not name shows nothing, so porting a class
/// never edits this file. Showing one of its fields is a deliberate edit here.
pub fn power_just_applied(d: &PowerData) -> bool {
    match d {
        PowerData::Vulnerable(f) => f.just_applied,
        PowerData::Weakened(f) => f.just_applied,
        PowerData::Frail(f) => f.just_applied,
        _ => false,
    }
}

/// The public second number of a power's tooltip (`powers.amount2`, schema 1.3): Combust's
/// `hpLoss` (its text: "lose N HP, deal M damage", J:powers/CombustPower.java:51); since schema
/// 1.10 Panache's `damage` ("If you play N more cards this turn, deal M damage to ALL enemies",
/// J:powers/PanachePower.java:32-38; a second Panache adds to it, :41-45) and The Bomb's `damage`
/// ("At the end of N turns, deal M damage to ALL enemies", J:powers/TheBombPower.java:45-51; each
/// Bomb is its own power). Since schema 2.0 two of the other characters' powers: Deva Form's
/// `energyGainAmount` (the energy the next turn's start gives: its tooltip prints it, "At the
/// start of your turn, gain N Energy and increase this gain by M", J:powers/watcher/
/// DevaPower.java:33-39; it grows by `amount` every turn, :42-47, and by one per stack, :27-30,
/// so `amount` alone does not say it) and Echo Form's `cardsDoubledThisTurn` (the cards it has
/// played twice this turn, J:powers/EchoPower.java:44-47: the tooltip prints `amount` alone,
/// but the count follows from this turn's plays, which the player saw, and it decides whether
/// the next card is doubled when Echo Form was played or stacked mid-turn; the argument that
/// shows Necronomicon's `activated`, [`relic_aux`]). No other ported power's tooltip shows a
/// second number: their `updateDescription` reads `amount` alone, or a relic the player holds
/// (Vulnerable's and Weak's percentages), and the other fields of the port's powers are
/// constants, flags of the owner's side or consumed before the next decision (`DoubleDamage`'s
/// `justApplied`, Mantra's `PRAYER_REQUIRED`, Rebound's `justEvoked`: the field scan of
/// docs/research/2026-11-22-multichar/switch/README.md §1.2). Hidden (0) for every other power,
/// as for [`power_just_applied`].
pub fn power_amount2(d: &PowerData) -> i32 {
    match d {
        PowerData::Combust(f) => f.hp_loss,
        PowerData::Panache(f) => f.damage,
        PowerData::TheBomb(f) => f.damage,
        PowerData::DevaForm(f) => f.energy_gain_amount,
        PowerData::EchoForm(f) => f.cards_doubled_this_turn,
        _ => 0,
    }
}

/// The relic whose own deck grid is up (schema 1.10: the DECK_SELECT's opener,
/// `select_source_kind` RELIC): Astrolabe, Empty Cage, the three Bottled relics and Dolly's
/// Mirror clear their `cardsSelected`/`cardSelected` flag in `onEquip` when they open
/// `gridSelectScreen` and set it again when their `update()` poll consumes the pick
/// (J:relics/Astrolabe.java:25-45, J:relics/EmptyCage.java:25-48, J:relics/BottledFlame.java:30-50,
/// J:relics/DollysMirror.java:23-33). Public: the grid's message is the relic's ("Choose 3 cards
/// for Astrolabe.", "Choose a card for Bottled Flame.", DESCRIPTIONS[1]), shown right after the
/// relic was obtained. Returns the purpose its message gives, or `None` when the relic is not
/// waiting on its grid (every other relic, and these ones before and after it).
pub fn relic_grid_purpose(d: &RelicData) -> Option<SelectPurpose> {
    match d {
        // "Transform 3 cards, then Upgrade them" (its grid opens with forTransform false).
        RelicData::Astrolabe(f) if !f.cards_selected => Some(SelectPurpose::Transform),
        RelicData::EmptyCage(f) if !f.cards_selected => Some(SelectPurpose::Remove),
        RelicData::BottledFlame(f) if !f.card_selected => Some(SelectPurpose::Bottle),
        RelicData::BottledLightning(f) if !f.card_selected => Some(SelectPurpose::Bottle),
        RelicData::BottledTornado(f) if !f.card_selected => Some(SelectPurpose::Bottle),
        RelicData::DollysMirror(f) if !f.card_selected => Some(SelectPurpose::Duplicate),
        _ => None,
    }
}

/// The relic fields that are public or derivable from the public history (`relics.aux0`, `aux1`,
/// schema 1.3): Art of War's `gainEnergyNext` (the relic pulses while it is set,
/// J:relics/ArtOfWar.java:30-56) and Necronomicon's `activated` (its `checkTrigger()`: this
/// turn's first 2-cost attack is still to be replayed, J:relics/Necronomicon.java:53-86; it shows
/// only as a pulse while a 2-cost attack is dragged, but it follows from this turn's plays). Every
/// other relic field is hidden (0); hidden is the default, as for [`monster_aux`]. (The grid
/// relics' selected flags show as a deck grid's opener instead: [`relic_grid_purpose`]. One
/// whitelisted field is the base class's, not the class's own: [`relic_public_aux`].)
pub fn relic_aux(d: &RelicData) -> [i32; 2] {
    match d {
        RelicData::ArtOfWar(f) => [f.gain_energy_next as i32, 0],
        RelicData::Necronomicon(f) => [f.activated as i32, 0],
        _ => [0, 0],
    }
}

/// `relics.aux0`, `aux1` of a relic object: [`relic_aux`] of its class's fields, and since schema
/// 2.0 Emotion Chip's `pulse` (`AbstractRelic.pulse`, the base class's field, which this class
/// reads in logic: HP was lost since the last turn start, so the next turn's start triggers
/// every orb's passive, J:relics/EmotionChip.java:22-26, 30-36). Public: the relic pulses on
/// the relic bar while it is set (`beginLongPulse`). Written at combat decisions (`in_combat`)
/// and 0 elsewhere, as the other columns of schema 2.0 (the flag is set in combat alone, :31,
/// and a victory clears it, :42). No other class's `pulse` is shown (Slaver's Collar reads it
/// too, at a victory: nothing a decision depends on).
pub fn relic_public_aux(r: &Relic, in_combat: bool) -> [i32; 2] {
    match r.id {
        RelicId::EmotionChip => [(in_combat && r.pulse) as i32, 0],
        _ => relic_aux(&r.data),
    }
}

/// `relics.need_attack`, `need_skill`, `need_power` of a relic (schema 2.2), in the game's
/// card-type order (`AbstractCard.CardType`: ATTACK, SKILL, POWER): for Orange Pellets at a
/// combat decision, whether a card of that type is **still to be used this turn** before the
/// relic removes the player's debuffs, i.e. the class's static flag for the type is clear
/// (J:relics/OrangePellets.java:11-13; set by `onUseCard`, :32-39, which runs in
/// `UseCardAction`'s constructor before any of the card's own actions; all three cleared at
/// every turn start, :25-29, the battle-start block's included, and by the trigger itself,
/// :41-47). False for every other relic and at every decision out of combat.
///
/// **Public** (docs/research/2026-12-11-runic-dome/hidden-information.md §7): the flags are a
/// function of whether the relic is held and of the types of the cards used since the turn's
/// start or the last trigger, each of which the player watched being used (a copy's and an
/// autoplay's card too: it is on screen from the moment it is played). They read no pile order,
/// stream or monster field. The game draws nothing for them, so they are public as
/// Necronomicon's `activated` is ([`relic_aux`]): they follow from this turn's plays. They are
/// the engine's values as they stand, also between END TURN and the next turn's start (no card
/// use with the hook comes before the reset there).
///
/// **Why 0 out of combat:** the statics outlive the fight (nothing clears them at a victory),
/// so between fights they hold the last fight's flags, which no decision depends on (the
/// battle-start block resets them before any card, J:rooms/AbstractRoom.java:272) and which a
/// state adopted between fights need not know. `in_combat` is the gate [`relic_public_aux`]
/// uses: the room in COMBAT ([`PublicView::in_combat`]).
///
/// The flags are the class's, not the object's (`RelicStatics`): two copies in a spec show the
/// same bits (the first copy's trigger clears them and the second copy's hook then sets the
/// played card's flag again, `sts_engine::relics::orange_pellets`).
pub fn relic_need(id: RelicId, statics: &RelicStatics, in_combat: bool) -> [bool; 3] {
    if id != RelicId::OrangePellets || !in_combat {
        return [false; 3];
    }
    [
        !statics.orange_pellets_attack,
        !statics.orange_pellets_skill,
        !statics.orange_pellets_power,
    ]
}

/// The public AI history of a monster (`monsters.aux0`, `aux1`; M1 plan Decision 11).
/// SlaverRed's `usedEntangle` is public (the player saw the net) and can fall outside the three
/// executed moves the table shows, so it is `aux0`. Every other AI field is hidden: Cultist's
/// and JawWorm's M0 fields, Louse `isOpen`/`biteDamage`, the Slaver and FungiBeast damage and
/// amount fields, SlaverRed's `firstTurn` (always false at a decision).
///
/// Hidden is the default, as for [`power_just_applied`].
///
/// Since schema 1.3 also the Act-1 bosses' state that is public or derivable from the public
/// history: Hexaghost's lit orbs (`orbActiveCount`, aux0: on screen, the orbs around it light one
/// per turn and its Inferno follows the sixth), The Guardian's mode (`isOpen`, aux0: on screen,
/// offensive or defensive stance) and its mode shift threshold (`dmgThreshold`, aux1:
/// ModeShift's starting amount, not on screen in Defensive Mode but 30 + 10 × the shifts seen at
/// A0, and the power shows it once it is re-applied).
///
/// **Acts 2-3 (M5; schema 1.13):** a monster's public state outside its powers, its intent and
/// its executed moves (a counter, a form or a stance the screen shows, or one the public history
/// fixes but the table's three last moves can lose) joins here as one arm per class, `aux0` and
/// `aux1` (`monsters` 21-23 are reserved for a class that needs more, a schema minor), as each
/// class's porter reports it; the arm's comment cites the Java field and says why it is public.
/// The arms of classes not ported yet are dead until their port (which moves the observation of
/// the fights it opens anyway). From the porters' reports (2026-10-06):
/// - Champ (J:monsters/city/Champ.java:76-80, 256-283): `thresholdReached` (aux0: set by the
///   getMove that first finds it under half its HP, which picks Anger, the Buff intent the player
///   sees; from then on it executes instead of taunting) and `forgeTimes` (aux1: the Defensive
///   Stances it has chosen, at most 2, each seen as its intent; its Metallicize shows their sum
///   only through the level's `forgeAmt`). `numTurns` (the taunt every fourth move before the
///   threshold) follows from the executed moves and the intent.
/// - Bronze Automaton (J:monsters/city/BronzeAutomaton.java:54-55, 138-160): `numTurns` (aux0:
///   the Flails and Boosts chosen since the last Hyper Beam; the Beam comes at 4), which the three
///   last moves cannot always count (from A19 a Boost follows the Beam without counting).
///   `firstTurn` is `turns_taken` 0.
/// - Bronze Orb (J:monsters/city/BronzeOrb.java:35, 92-96): `usedStasis` (aux0: the player saw its
///   Stasis; it uses it once).
/// - The Collector (J:monsters/city/TheCollector.java:57-62, 173-184): `ultUsed` (aux0: its Mega
///   Debuff, seen, comes once from its third turn). `turnsTaken` is `turns_taken`,
///   `initialSpawn` is `turns_taken` 0, `enemySlots` the Torch Heads on screen.
///
/// **TheBeyond (schema 1.15)**, from the porters' reports and the orchestrator (2026-10-07):
/// - Giant Head (J:monsters/beyond/GiantHead.java:42, 76-80, 84-107, 148-165): `count` (aux0:
///   the countdown it shouts at every Glare and Count, "#r~4...~": 5, one less per move rolled
///   and one less at A18's start, down to -6; once it is at most 1 the move is It Is Time, whose
///   damage is `startingDeathDmg - 5 * count`).
/// - Awakened One (J:monsters/beyond/AwakenedOne.java:59, 285-330): `form1` (aux0: the phase, 1
///   until the first death's half death).
/// - Time Eater (J:monsters/beyond/TimeEater.java:57, 170-173): `usedHaste` (aux0: the Haste the
///   player saw, once below half HP).
/// - Writhing Mass (J:monsters/beyond/WrithingMass.java:34, 114-115, 161): `usedMegaDebuff`
///   (aux0: its Implant, seen, which comes once).
///
/// TheBeyond's others, reviewed with nothing to add: Maw (`turnCount` is `turns_taken` + 2: 1,
/// then one per move rolled, the init roll's first; `roared`, its first move always the Roar, is
/// `turns_taken` > 0), Transient
/// (`count` is its attacks, `turns_taken`; the next one's damage is its intent), Exploder
/// (`turnCount`: its Explosive power counts down), Spiker (`thornsCount`: its Thorns amount over
/// the start's, which the ascension fixes, 2 per Spike), Nemesis (`scytheCooldown` only gates the
/// Scythe through `<= 0`: a Scythe in the intent or the last executed move), Deca and Donu
/// (`isAttacking` alternates: the intent and the last move), Reptomancer, Snake Dagger, Darkling
/// (`firstMove` is false from the first roll on; a Darkling's `nipDmg` is a rolled stat its Nip
/// intent shows, hidden before; its half death is a column), Orb Walker, Repulsor, Spire Growth
/// (no state).
///
/// Reviewed with nothing to add (the state shows through the intent, the executed moves, the
/// powers or the creature columns, or is hidden): Book of Stabbing (`stabCount` is a Multi-Stab
/// intent's hit count), Gremlin Leader, the three Slavers, Snecko, Spheric Guardian, Shelled
/// Parasite, Snake Plant, Chosen, Centurion, Healer, the Bandits, Torch Head, Byrd (`isFlying` is
/// Flight's presence). Mugger's and Looter's `stolenGold` (the gold it returns as a reward if it
/// dies) follows from the gold the player saw taken, so neither is an `aux` arm: since schema 1.24
/// both show in columns of their own, `monsters.stolen_gold` and `gold_at_risk`, behind the
/// `sts.gold_escrow` flag ([`monster_escrow`]), so that observations without it do not move. An
/// arm is an observation change: add it with the class's port or right after, never by guessing.
///
/// **TheEnding (schema 1.16)**, from A4-M's report and track A4-E (2026-10-07):
/// - Corrupt Heart (J:monsters/ending/CorruptHeart.java:52, 141-170): `buffCount` (aux0: the
///   buffs it has executed, each seen as its Buff intent and the powers it gained; the next buff
///   is Artifact 2, Beat of Death +1, Painful Stabs, +10 Strength, then +50 Strength by it). It is
///   `floor((turns_taken - 1) / 3)` once the first turn's Debilitate is behind it, but the column
///   says it outright. `moveCount` (the attack/attack/buff cycle) follows from `turns_taken` and
///   the intent; `isFirstMove` is `turns_taken` 0; `bloodHitCount` is the Blood Shots intent's
///   hit count.
///
/// Spire Shield and Spire Spear, reviewed with nothing to add: `moveCount` is `turns_taken` + 1
/// (the init roll counts), and Spear's `skewerCount` is the ascension's (the Skewer intent's hit
/// count).
///
/// **Under Runic Dome (schema 2.1; the stage 2 review's finding):** two of these fields are
/// written by the roll itself, on the path that picks one move (Champ's `forgeTimes` where the
/// roll picks Defensive Stance, J:monsters/city/Champ.java:271-276; Bronze Orb's `usedStasis`
/// where it picks Stasis, J:monsters/city/BronzeOrb.java:93-95). Without Dome the move is on
/// screen and the field is public with it; under Dome the raw field would tell the hidden move.
/// The columns then show the field as of the monster's last executed move
/// ([`PublicView::public_aux`]). The other fields a `getMove` writes are written on every path
/// or on a branch the public state decides (Champ's `thresholdReached` and the Time Eater's
/// `usedHaste` by their HP, Bronze Automaton's `numTurns` and Giant Head's `count` whatever
/// the roll draws), and the rest by executed turns and by triggers the player sees: public
/// under Dome as they are. **An arm whose field a roll writes on one move's path needs its
/// line in `public_aux`** (`the_whole_observation_ignores_the_hidden_move` in
/// `tests/it/sts_intents.rs` swaps every hidden move over every encounter and fails without).
pub fn monster_aux(ai: &MonsterAi) -> [i32; 2] {
    match ai {
        MonsterAi::SlaverRed(f) => [f.used_entangle as i32, 0],
        MonsterAi::Hexaghost(f) => [f.orb_active_count, 0],
        MonsterAi::TheGuardian(f) => [f.is_open as i32, f.dmg_threshold],
        MonsterAi::Champ(f) => [f.threshold_reached as i32, f.forge_times],
        MonsterAi::BronzeAutomaton(f) => [f.num_turns, 0],
        MonsterAi::BronzeOrb(f) => [f.used_stasis as i32, 0],
        MonsterAi::TheCollector(f) => [f.ult_used as i32, 0],
        // Schema 1.15.
        MonsterAi::GiantHead(f) => [f.count, 0],
        MonsterAi::AwakenedOne(f) => [f.form1 as i32, 0],
        MonsterAi::TimeEater(f) => [f.used_haste as i32, 0],
        MonsterAi::WrithingMass(f) => [f.used_mega_debuff as i32, 0],
        // Schema 1.16.
        MonsterAi::CorruptHeart(f) => [f.buff_count, 0],
        _ => [0, 0],
    }
}

/// The byte of class `id`'s move `name` in the vocabulary (`generated::monsters::MOVES`), at
/// compile time.
const fn move_byte(id: MonsterId, name: &str) -> i8 {
    use sts_engine::generated::monsters::MOVES;
    let mut i = 0;
    while i < MOVES.len() {
        let d = &MOVES[i];
        if d.monster as u16 == id as u16 && d.name.len() == name.len() {
            let (a, b) = (d.name.as_bytes(), name.as_bytes());
            let mut k = 0;
            while k < a.len() && a[k] == b[k] {
                k += 1;
            }
            if k == a.len() {
                return d.byte;
            }
        }
        i += 1;
    }
    panic!("not a move of the vocabulary")
}

/// The moves whose roll writes a whitelisted field ([`PublicView::public_aux`]).
const CHAMP_DEFENSIVE_STANCE: i8 = move_byte(MonsterId::Champ, "DEFENSIVE_STANCE");
const BRONZE_ORB_STASIS: i8 = move_byte(MonsterId::BronzeOrb, "STASIS");

/// A thief's escrow: a Looter's or Mugger's `stolenGold` (J:monsters/exordium/Looter.java:48, 99,
/// 134; J:monsters/city/Mugger.java:46, 97, 136), the gold its hits took (`min(goldAmt, gold)`
/// each, added before the stealing DamageAction takes it), which its death returns as the room's
/// STOLEN_GOLD reward and its escape keeps. `None` for every other class. Public: the sum of the
/// gold the player saw that thief take.
pub fn thief_escrow(ai: &MonsterAi) -> Option<i32> {
    match ai {
        MonsterAi::Looter(f) => Some(f.stolen_gold),
        MonsterAi::Mugger(f) => Some(f.stolen_gold),
        _ => None,
    }
}

/// `monsters.stolen_gold` and `gold_at_risk` (schema 1.24, written with `sts.gold_escrow`): a
/// thief's escrow ([`thief_escrow`]; 0 for every other monster) and the escrow again while its
/// next move is its escape, else 0. The escape is next when the intent is ESCAPE (the move only
/// its Smoke Bomb's SetMoveAction sets, J:monsters/exordium/Looter.java:118,
/// J:monsters/city/Mugger.java:120; the turn start's `createIntent` shows it) and the thief is
/// neither dying (its death has returned the escrow) nor escaping already. Under Runic Dome the
/// intent column shows HIDDEN, but this one is still public: an executed SMOKE_BOMB
/// (`last_move_1`) is always followed by ESCAPE.
pub fn monster_escrow(m: &Monster) -> (i32, i32) {
    let Some(gold) = thief_escrow(&m.ai) else {
        return (0, 0);
    };
    let escapes_next = m.intent == Intent::Escape && !m.c.is_dying && !m.c.is_escaping;
    (gold, if escapes_next { gold } else { 0 })
}

/// The card a power holds, public on its tooltip (`powers.card_id`, `card_upgrades`; schema
/// 1.13): StasisPower's `card` (J:powers/StasisPower.java:15-31, "... is holding X": the Bronze
/// Orb's stolen card, returned to the hand when the Orb dies); since schema 2.0 Nightmare's
/// `card` (J:powers/NightmarePower.java:30-32: "Add N X into your hand next turn", the card's
/// name with its upgrade mark). `None` for every other power.
///
/// **Since schema 2.3 its raw `cost` and `freeToPlayOnce` too** (`powers.card_cost`,
/// `card_free_to_play_once`; the user, 2026-12-16): Nightmare's copy is
/// `makeStatEquivalentCopy` then `resetAttributes` (J:powers/NightmarePower.java:24-25;
/// J:cards/AbstractCard.java:839-864 copies `cost`, `costForTurn` and `freeToPlayOnce`,
/// :2522-2532 sets `costForTurn` back to `cost`), so the copies it adds keep a cost Madness,
/// Enlightenment's upgrade or Snecko Eye changed, and are free when the chosen card was (Setup,
/// Forethought). Public: the chosen card's two fields were on its hand row at the choice, and
/// nothing changes the held copy; the Bronze Orb's card left the draw pile, whose multiset of
/// rows (both fields included) is public before and after
/// (docs/research/2026-12-11-runic-dome/hidden-information.md section 8).
///
/// **Accepted and recorded** (the switch design's O12, the review's N6): the columns show the
/// held card's id, upgrades, cost and free flag alone, so a card whose numbers changed during
/// the fight (a Genetic Algorithm's block, a Claw's damage) is shown with its plain numbers.
/// Rare; no column is added for them (the user's scope of 2026-12-16: the cost first).
pub fn power_card(g: &Game, d: &PowerData) -> Option<HeldCard> {
    let held = match d {
        PowerData::Stasis(f) => f.card,
        PowerData::NightTerror(f) => f.card,
        _ => None,
    }?;
    let c = &g.cards[held];
    Some(HeldCard {
        id: c.id,
        upgrades: c.times_upgraded,
        cost: c.cost,
        free_to_play_once: c.free_to_play_once,
    })
}

/// What the UI draws over a monster (J:monsters/AbstractMonster.java:782-792, 824-846).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntentPublic {
    /// `None` where the UI draws no intent (`HIDDEN` in the table).
    pub intent: Option<Intent>,
    /// The number on an attack intent (per hit); 0 otherwise.
    pub dmg: i32,
    /// The hit count on an attack intent (1 for a single hit); 0 otherwise.
    pub hits: i32,
}

/// The public state of one non-gone monster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonsterPublic {
    pub id: MonsterId,
    /// Spawn rank within the combat: the number of monster-list members built before it (0 for
    /// the first). A dense rank, not the handle: Exordium Wildlife burns handles on the
    /// candidates it discards (M1 plan Decision 4).
    pub spawn: i32,
    /// Position in the Java monster list (dead and escaped monsters stay in it).
    pub list_pos: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub block: i32,
    pub intent: IntentPublic,
    pub half_dead: bool,
    pub dying: bool,
    pub escaping: bool,
    pub minion: bool,
    /// A card may target it: `!isDying && !isEscaping && currentHealth > 0`
    /// (J:characters/AbstractPlayer.java:847, 996).
    pub card_targetable: bool,
    /// A potion may target it: `!isDying` (J:ui/panels/PotionPopUp.java:216).
    pub potion_targetable: bool,
    /// Executed moves, most recent first.
    pub last_moves: [Option<MoveId>; 3],
    pub turns_taken: i32,
    /// The whitelisted AI history ([`monster_aux`]).
    pub aux: [i32; 2],
    /// A thief's escrow and the escrow at risk of its escape next ([`monster_escrow`]; schema
    /// 1.24: the encoder writes them only with `sts.gold_escrow`).
    pub stolen_gold: i32,
    pub gold_at_risk: i32,
}

/// The monster target rows (DESIGN §7.2): the non-gone monsters in Java list order, at most
/// [`MAX_MONSTERS`]. The default has no row (out of combat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonsterRows {
    /// Java list index of each row.
    pub idx: [usize; MAX_MONSTERS],
    pub n: usize,
    /// Non-gone monsters past the last row (DESIGN §7.2 says there are at most 6).
    pub overflow: usize,
}

impl Default for MonsterRows {
    fn default() -> Self {
        MonsterRows {
            idx: [0; MAX_MONSTERS],
            n: 0,
            overflow: 0,
        }
    }
}

impl MonsterRows {
    /// The row of the monster at Java list index `k`, if it has one.
    pub fn row_of(&self, k: usize) -> Option<usize> {
        self.idx[..self.n].iter().position(|&i| i == k)
    }
}

/// The public scalars of the player and the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerPublic {
    pub hp: i32,
    pub max_hp: i32,
    pub block: i32,
    /// `EnergyPanel.totalCount`.
    pub energy: i32,
    pub energy_master: i32,
    pub gold: i32,
    pub potion_slots: i32,
    pub is_dead: bool,
}

/// A potion slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PotionPublic {
    pub id: Option<PotionId>,
    /// The potion's `potency` (`getPotency()`: the A0 value, Entropic Brew's the slot count,
    /// doubled under Sacred Bark, as its tooltip shows it); 0 for an empty slot.
    pub potency: i32,
}

/// A relic as the relic bar shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelicPublic {
    pub id: RelicId,
    pub counter: i32,
    pub used_up: bool,
    pub grayscale: bool,
    /// The whitelisted relic fields ([`relic_aux`]).
    pub aux: [i32; 2],
    /// Schema 2.2: the card types still to be used this turn for the relic to trigger, as
    /// ATTACK, SKILL, POWER ([`relic_need`]: Orange Pellets at a combat decision; false for
    /// every other relic and out of combat).
    pub need: [bool; 3],
}

/// An orb slot as it is drawn around the player (schema 2.0): the orb's class (an empty slot is
/// `OrbId::Empty`) and the two numbers its tooltip shows, after Focus
/// (J:orbs/AbstractOrb.java:24-29, `applyFocus`, :64-73; each class's `updateDescription`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrbPublic {
    pub id: OrbId,
    /// `passiveAmount`.
    pub passive: i32,
    /// `evokeAmount`.
    pub evoke: i32,
}

/// Which select screen is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectScreen {
    /// `HandCardSelectScreen` (HAND_SELECT).
    Hand,
    /// `GridCardSelectScreen` over a combat pile (GRID_SELECT).
    Grid,
    /// `CardRewardScreen` in combat (CARD_CHOICE: `customCombatOpen`'s choice of one card).
    Choice,
    /// `GridCardSelectScreen` over the master deck (DECK_SELECT, schema 1.8: a campfire's Smith
    /// or Toke, an event's or Neow's deck grid, the shop's purge). Its cards are GRID rows with
    /// `group` DECK.
    Deck,
    /// `CardRewardScreen` out of combat (CARD_REWARD, schema 1.8: a reward item's cards). Its
    /// cards are OFFER_REWARD rows.
    Reward,
}

/// What opened a select screen (the card played, or the relic, potion or power whose own action
/// it is; out of combat the relic whose own deck grid it is, else the room's campfire, event,
/// shop or Neow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectSource {
    None,
    Card(CardId),
    Relic(RelicId),
    Potion(PotionId),
    /// A power the player holds, whose hook queued the select's action (schema 2.0:
    /// `select_source_kind` POWER, `select_source_id` the power id + 1).
    Power(PowerId),
    /// A rest site's option (Smith's upgrade grid, Toke's purge grid).
    Campfire(CampfireOptionKind),
    /// An event's deck grid (the event; `select_source_id` is its id + 1).
    Event(EventId),
    /// The shop's purge grid (track S).
    Shop,
    /// Neow's deck grids (`select_source_id` is `EventId::Neow` + 1).
    Neow,
}

/// The public state of the select screen that is up: what its message and buttons show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectPublic {
    pub screen: SelectScreen,
    pub source: SelectSource,
    pub purpose: SelectPurpose,
    /// The fewest picks after which the confirm button is enabled (for a grid that closes
    /// itself, its pick count).
    pub min: i32,
    /// Java's pick count: `numCardsToSelect` or `numCards` (99 for "any number").
    pub max: i32,
    /// Picks so far.
    pub picked: i32,
    pub any_number: bool,
    /// Confirm is enabled with no pick (`min == 0`).
    pub can_pick_zero: bool,
}

/// The fewest picks after which a hand select's confirm button is enabled: Java's button rules
/// replayed from `open` (J:screens/select/HandCardSelectScreen.java:537-563) through each pick's
/// `refreshSelectedCards` (:255-352) and `updateSelectedCards`' empty-selection disable
/// (:430-478). With `anyNumber` and not `canPickZero` one pick of several leaves the button as
/// it was (disabled), so that screen needs two. Confirm is not monotone in the picks: with
/// `canPickZero` and neither `anyNumber` nor `upTo`, Java enables it at 0 picks, disables it at
/// 1..num−1 and enables it again at `num` (no call site opens that screen; the mask has the
/// exact rule).
pub fn hand_select_min(num: i32, any_number: bool, can_pick_zero: bool, up_to: bool) -> i32 {
    // open(): canPickZero enables, otherwise disables; updateSelectedCards then disables an
    // empty selection unless canPickZero.
    let mut disabled = !can_pick_zero;
    if !disabled {
        return 0;
    }
    // Picks beyond the hand's ten cards cannot happen; `num` bounds the loop.
    for n in 1..=num.clamp(0, 16) {
        if up_to || n == num || (n > 1 && any_number && !can_pick_zero) {
            disabled = false;
        } else if n != num && !any_number {
            disabled = true;
        } else if any_number && can_pick_zero {
            disabled = false;
        }
        if !disabled {
            return n;
        }
    }
    num
}

/// The `loc` code of the pile a grid shows.
fn pile_loc(p: Pile) -> Loc {
    match p {
        Pile::Draw => Loc::Draw,
        Pile::Hand => Loc::Hand,
        Pile::Discard => Loc::Discard,
        Pile::Exhaust => Loc::Exhaust,
        Pile::Limbo => Loc::Limbo,
    }
}

/// The cards an open grid shows: a combat pile (`targetGroup` a `CardGroup` of the combat), the
/// master deck's cards at `deck_target`'s indices (an out-of-combat grid, schema 1.8), or new
/// card objects to pick from out of combat (The Library's, `arena_target`; schema 1.14).
#[derive(Clone, Copy)]
enum GridCards<'a> {
    Pile {
        pile: Pile,
        cards: &'a [CardRef],
        selected: &'a [CardRef],
        /// The Scry grid (schema 2.0): `cards` are the draw pile's top cards in pile order,
        /// `cards[i]` at offset `i` from the top (J:actions/utility/ScryAction.java:44-55), and
        /// the screen shows them in that order, so each card's position is public.
        top_first: bool,
    },
    Deck {
        indices: &'a [usize],
        selected: &'a [usize],
    },
    Offer {
        cards: &'a [CardRef],
        selected: &'a [CardRef],
    },
}

/// An open grid select: its cards, as a multiset with each card's picked flag. Its rows keep the
/// cards' cached fields, pile cards' too: the mask resolves a GRID row's pick by these rows'
/// groups from `&Game` alone (`mask::rows_into`), which cannot run a refresh.
#[derive(Clone, Copy)]
pub struct GridView<'a> {
    g: &'a Game,
    cards: GridCards<'a>,
}

impl GridView<'_> {
    /// The `loc` code of the group the grid shows (`targetGroup`): a combat pile, or DECK.
    pub fn source(&self) -> Loc {
        match self.cards {
            GridCards::Pile { pile, .. } => pile_loc(pile),
            GridCards::Deck { .. } => Loc::Deck,
            GridCards::Offer { .. } => Loc::OfferGrid,
        }
    }

    pub fn len(&self) -> usize {
        match self.cards {
            GridCards::Pile { cards, .. } | GridCards::Offer { cards, .. } => cards.len(),
            GridCards::Deck { indices, .. } => indices.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the grid shows the draw pile's top cards in pile order (the Scry grid, schema
    /// 2.0): each card then has a public position, and its key carries it.
    pub fn top_first(&self) -> bool {
        matches!(
            self.cards,
            GridCards::Pile {
                top_first: true,
                ..
            }
        )
    }

    /// The grid as a multiset: `buf` (cleared first) gets `(key(card, picked, pos), grid index)`
    /// for every card, sorted, so equal keys are adjacent and each run starts at its lowest grid
    /// index, the instance a pick of that row resolves to (DESIGN §7.3). `key` must be a pure
    /// function of its arguments; the index is for the mask's pick resolution only (the position
    /// in `targetGroup`: `pick grid <i>`). `pos` is `None` for every grid but the Scry grid
    /// ([`Self::top_first`]), where it is the card's offset from the top of the draw pile, which
    /// the screen shows: a key that holds it makes each shown card a run of its own, so two
    /// equal cards are two rows and the pick says which one goes.
    pub fn sorted_entries<K: Ord>(
        &self,
        buf: &mut Vec<(K, u32)>,
        key: impl Fn(&CardPublic, bool, Option<u32>) -> K,
    ) {
        buf.clear();
        match self.cards {
            GridCards::Pile {
                cards,
                selected,
                top_first,
                ..
            } => {
                for (i, &c) in cards.iter().enumerate() {
                    let picked = selected.contains(&c);
                    let pos = top_first.then_some(i as u32);
                    buf.push((
                        key(&CardPublic::of(&self.g.cards[c]), picked, pos),
                        i as u32,
                    ));
                }
            }
            GridCards::Offer { cards, selected } => {
                for (i, &c) in cards.iter().enumerate() {
                    let picked = selected.contains(&c);
                    buf.push((
                        key(&CardPublic::of(&self.g.cards[c]), picked, None),
                        i as u32,
                    ));
                }
            }
            GridCards::Deck { indices, selected } => {
                for (i, &k) in indices.iter().enumerate() {
                    let picked = selected.contains(&k);
                    let c = &self.g.player.master_deck[k];
                    buf.push((key(&CardPublic::of(c), picked, None), i as u32));
                }
            }
        }
        buf.sort_unstable();
    }
}

/// The master deck (out of combat): only its size and its sorted multiset of card keys are
/// public (the deck's order is the real game's deck-view order, which carries no information
/// the agent needs; the grouping bounds the rows, DESIGN §7.4).
#[derive(Clone, Copy)]
pub struct DeckView<'a> {
    g: &'a Game,
}

impl DeckView<'_> {
    pub fn len(&self) -> usize {
        self.g.player.master_deck.len()
    }

    pub fn is_empty(&self) -> bool {
        self.g.player.master_deck.is_empty()
    }

    /// The deck as a multiset: `buf` (cleared first) gets `key(card)` for every card, sorted.
    pub fn sorted_keys<K: Ord>(&self, buf: &mut Vec<K>, key: impl Fn(&CardPublic) -> K) {
        buf.clear();
        for c in &self.g.player.master_deck {
            buf.push(key(&CardPublic::of(c)));
        }
        buf.sort_unstable();
    }
}

/// `schema::E_OPTION_KIND` codes (positions in its `values`; a test checks them).
pub const OPTION_KIND_MAP: i32 = 1;
pub const OPTION_KIND_EVENT: i32 = 2;
pub const OPTION_KIND_NEOW: i32 = 3;
pub const OPTION_KIND_REWARD: i32 = 4;
pub const OPTION_KIND_SHOP_RELIC: i32 = 5;
pub const OPTION_KIND_SHOP_POTION: i32 = 6;
pub const OPTION_KIND_SHOP_PURGE: i32 = 7;
pub const OPTION_KIND_CAMPFIRE: i32 = 8;
pub const OPTION_KIND_BOSS_RELIC: i32 = 9;
pub const OPTION_KIND_CHEST: i32 = 10;
pub const OPTION_KIND_SINGING_BOWL: i32 = 11;
pub const OPTION_KIND_MATCH_SLOT: i32 = 12;
/// The shop room's merchant (`opt 0` opens the shop screen; schema 1.8 appends it).
pub const OPTION_KIND_SHOP: i32 = 13;

/// The per-kind option codes, frozen in v1.2 (`test_freeze.py`; the reviewer's finding on the
/// M3 exit's freeze: an ordinal cast moves with any reordering of the engine's enum, so each code
/// is written out). Each is Java's ordinal + 1 (0 = none); `meta::vocab_names` names them in code
/// order (`reward_type`, `campfire_option`, `chest_kind`, `neow_type`, `neow_drawback`), and
/// `sts_act`'s checks pin them against literal tables.
///
/// A REWARD option's `content_id`: `RewardItem.RewardType` (J:rewards/RewardItem.java:673-681).
pub const fn reward_type_code(t: RewardType) -> i32 {
    match t {
        RewardType::Card => 1,
        RewardType::Gold => 2,
        RewardType::Relic => 3,
        RewardType::Potion => 4,
        RewardType::StolenGold => 5,
        RewardType::EmeraldKey => 6,
        RewardType::SapphireKey => 7,
    }
}

/// A CAMPFIRE option's `content_id`: the option's class (`ui/campfire/*Option`, in
/// `CampfireUI.initializeButtons`' order, J:rooms/CampfireUI.java:74-95).
pub const fn campfire_option_code(k: CampfireOptionKind) -> i32 {
    match k {
        CampfireOptionKind::Rest => 1,
        CampfireOptionKind::Smith => 2,
        CampfireOptionKind::Lift => 3,
        CampfireOptionKind::Toke => 4,
        CampfireOptionKind::Dig => 5,
        CampfireOptionKind::Recall => 6,
    }
}

/// A CHEST option's `content_id`: the chest's class (`rewards/chests/*Chest`).
pub const fn chest_code(k: ChestKind) -> i32 {
    match k {
        ChestKind::Small => 1,
        ChestKind::Medium => 2,
        ChestKind::Large => 3,
        ChestKind::Boss => 4,
    }
}

/// A NEOW option's `content_id`: `NeowReward.NeowRewardType` (J:neow/NeowReward.java:434-454).
pub const fn neow_type_code(t: NeowRewardType) -> i32 {
    match t {
        NeowRewardType::RandomColorless2 => 1,
        NeowRewardType::ThreeCards => 2,
        NeowRewardType::OneRandomRareCard => 3,
        NeowRewardType::RemoveCard => 4,
        NeowRewardType::UpgradeCard => 5,
        NeowRewardType::RandomColorless => 6,
        NeowRewardType::TransformCard => 7,
        NeowRewardType::ThreeSmallPotions => 8,
        NeowRewardType::RandomCommonRelic => 9,
        NeowRewardType::TenPercentHpBonus => 10,
        NeowRewardType::HundredGold => 11,
        NeowRewardType::ThreeEnemyKill => 12,
        NeowRewardType::RemoveTwo => 13,
        NeowRewardType::TransformTwoCards => 14,
        NeowRewardType::OneRareRelic => 15,
        NeowRewardType::ThreeRareCards => 16,
        NeowRewardType::TwoFiftyGold => 17,
        NeowRewardType::TwentyPercentHpBonus => 18,
        NeowRewardType::BossRelic => 19,
    }
}

/// A NEOW option's `p0`: `NeowReward.NeowRewardDrawback` (J:neow/NeowReward.java:416-422).
pub const fn neow_drawback_code(d: NeowRewardDrawback) -> i32 {
    match d {
        NeowRewardDrawback::None => 1,
        NeowRewardDrawback::TenPercentHpLoss => 2,
        NeowRewardDrawback::NoGold => 3,
        NeowRewardDrawback::Curse => 4,
        NeowRewardDrawback::PercentDamage => 5,
    }
}

/// `schema::E_OPTION_ENTITY` codes (schema 1.10; positions in its `values`; a test checks them):
/// the kind of the entity an EVENT row names (`p4`), whose id + 1 is `p5`.
pub const OPTION_ENTITY_CARD: i32 = 1;
pub const OPTION_ENTITY_POTION: i32 = 2;
pub const OPTION_ENTITY_RELIC: i32 = 3;
pub const OPTION_ENTITY_ENCOUNTER: i32 = 4;

/// An EVENT row's `p4..p6` for the entity its text names (`sts_engine::events::Named`): the
/// `E_OPTION_ENTITY` code, the id + 1, a card's upgrades; zeros for none.
pub fn named_entity(n: Option<Named>) -> [i32; 3] {
    match n {
        None => [0; 3],
        Some(Named::Card { id, upgrades }) => [OPTION_ENTITY_CARD, id.index() as i32 + 1, upgrades],
        Some(Named::Potion(id)) => [OPTION_ENTITY_POTION, id.index() as i32 + 1, 0],
        Some(Named::Relic(id)) => [OPTION_ENTITY_RELIC, id.index() as i32 + 1, 0],
        Some(Named::Encounter(id)) => [OPTION_ENTITY_ENCOUNTER, id.index() as i32 + 1, 0],
    }
}

/// One row of the `options` table (DESIGN §7.4; the contract the trainer's featurizer reads,
/// `python/sts_train/encoding/spec_data.py` `OPTION_CONTENT`): the i-th row is the decision's
/// `opt i`, so CHOOSE_OPTION row i chooses it. Per kind:
/// - **MAP** (a clickable node, in the map's order): `p0` x, `p1` y (the boss node is (−1, 15)),
///   `p2` the node's room symbol (`E_ROOM_SYMBOL`; EMERALD for the burning elite's node since
///   schema 1.16: [`node_symbol`]), `ref_row` its `map` table row;
/// - **REWARD** (every item of the reward screen, claimable or not): `content_id` the
///   `RewardItem.RewardType` ordinal + 1 (CARD 1, GOLD 2, RELIC 3, POTION 4, STOLEN_GOLD 5), `p0`
///   the gold of a GOLD or STOLEN_GOLD item (Golden Idol's bonus included: what the claim pays),
///   `p1` a RELIC item's relic id + 1, `p2` a POTION item's potion id + 1; since schema 1.16 `p3`
///   the row of the item's key-pair partner plus one, 0 without one (a chest's RELIC item and the
///   SAPPHIRE_KEY item the final act adds name each other, `relicLink`: the screen draws the chain
///   between them, and claiming one marks the other done with nothing given,
///   J:rewards/RewardItem.java:70-77, :346-353, :420-428); the keys' types are EMERALD_KEY 6 (the
///   burning elite's) and SAPPHIRE_KEY 7; a CARD item's cards are OFFER_REWARD card rows whose
///   `group` is the item's index;
/// - **CAMPFIRE** (the usable options, in button order): `content_id` the option's class ordinal
///   + 1 (REST 1, SMITH 2, LIFT 3, TOKE 4, DIG 5, RECALL 6), `p0` Rest's heal (`(int)(maxHealth *
///   0.3F)`, + 15 with Regal Pillow: the button's own text);
/// - **BOSS_RELIC** (the screen's relics): `content_id` the relic id + 1;
/// - **CHEST** (the closed chest, Cursed Key): `content_id` the chest's class ordinal + 1 (SMALL
///   1, MEDIUM 2, LARGE 3, BOSS 4); its pre-rolled reward is hidden until opened;
/// - **SINGING_BOWL** (a card reward's `opt 0` while the relic is held): `p0` 2 (the max HP);
/// - **EVENT** (the dialog's buttons in slot order, disabled ones included: the engine's
///   `events::options`): `content_id` the event id + 1, `p0` the button's label index (the
///   event's OPTIONS string it starts with; 23 the base "[ Proceed ]"), `p1..p3` the numbers its
///   text shows (a price, a heal, an HP cost: `DialogOption::params`); since schema 1.10 `p4..p6`
///   the entity the button's text names, or the page's text names for the button that leads to
///   it (`events::Named`, [`named_entity`]): `p4` its kind (`E_OPTION_ENTITY`: CARD 1, POTION 2,
///   RELIC 3, ENCOUNTER 4), `p5` its id + 1 in that kind's vocabulary, `p6` a card's upgrades
///   (We Meet Again's give-potion and give-card buttons, J:events/shrines/WeMeetAgain.java:34-36,
///   :48-50; Dead Adventurer's Search, Continue and Fight buttons the elite its intro names,
///   J:events/exordium/DeadAdventurer.java:60-74), else 0;
/// - **NEOW** (Neow's buttons in slot order): on the blessing screen `content_id` the
///   `NeowRewardType` ordinal + 1 and `p0` the `NeowRewardDrawback` ordinal + 1 (NONE is 1), `p1`
///   the button slot, and since schema 1.10 the label's numbers (`NeowReward::params`): `p2` the
///   drawback's (the max HP lost, `(int)(maxHealth * 0.1F)`, or the damage taken, `currentHealth /
///   10 * 3`; J:neow/NeowReward.java:64-75), `p3` the reward's (the max HP gained, 100 or 250
///   gold; :77-120), each 0 where the label has none; on the intro and proceed screens
///   `content_id` 0 and `p0` 0;
/// - **MATCH_SLOT** (Match and Keep's board, one row per card left on it, in board order:
///   `opt i` flips card i): `content_id` the card id + 1 once the player has seen the card face
///   up (the engine's `revealed`, kept when it turns face down again: the `event_memory` of
///   DESIGN §6 item 7), else 0; `p0` 1 while it lies face up now; since schema 1.10 `p1` the
///   seen card's upgrades (the board's cards pass through `onPreviewObtainCard`, so an egg shows
///   them upgraded, J:events/shrines/GremlinMatchGame.java:52-89), else 0;
/// - **SHOP** (the shop room, before the screen opens): one row, the merchant (`opt 0` opens the
///   screen; `confirm` is Proceed), `p0` the purge price;
/// - on the **shop screen** (the oracle's `opt i` counts the colored cards, the colorless cards,
///   the relic slots, the potion slots, then the purge): the cards are OFFER_SHOP card rows
///   ([`PublicView::for_each_shop_card`]: `pos` the slot, `price`), bought by their SELECT_CARD
///   (the mask maps `opt i` of a card slot to it, `super::mask`), and the option rows are the
///   rest in that order, row k = `opt (cards + k)`: **SHOP_RELIC** (`content_id` the relic id +
///   1, `p0` its price), **SHOP_POTION** (the potion id + 1, `p0` its price), **SHOP_PURGE**
///   (`p0` the purge's price; the row exists whether or not a purge is on offer; since schema
///   1.10 `p1` 1 while it is, `purgeAvailable`: the screen draws the removal service and lets
///   it be hovered and clicked only then, J:shop/ShopScreen.java:972, :1312, and a purge clears
///   it, :276, :490).
///
/// `enabled` is the env's: the row's `opt i` is in the mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptionPublic {
    /// An `OPTION_KIND_*` code.
    pub kind: i32,
    pub content_id: i32,
    pub p: [i32; 7],
    /// A MAP option's `map` row; 0 otherwise.
    pub ref_row: i32,
}

/// One node of the `map` table (DESIGN §7.4): the whole map is public (the real game shows it,
/// the path taken and the boss icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapNodePublic {
    /// The table row: `y * 7 + x`, or `MAP_ROWS - 1` (105) for the boss node.
    pub row: usize,
    /// The node's room symbol (`E_ROOM_SYMBOL`).
    pub symbol: i32,
    /// Bits 0, 1, 2: an edge to (x−1, x, x+1) on the row above.
    pub edges: u8,
    /// On the path taken (`pathX`/`pathY`, or the node's `taken`).
    pub visited: bool,
    /// `currMapNode`.
    pub current: bool,
    /// A map click could choose it next: connected to the current node (Wing Boots included),
    /// a row-0 node before the first room, the boss from row 14.
    pub reachable: bool,
}

/// The select-opening action classes the env names (DESIGN §7.4 select block): what their picks
/// are for, and whether the cards they hold out of every pile while their screen is up are
/// public (`true`: they left a public pile in view; SET_ASIDE rows). Every class that opens
/// `HandCardSelectScreen` or `GridCardSelectScreen` must be named here (the callers of
/// `hand_card_select_screen::open` and `grid_select_screen::open`); an unnamed one is loud in
/// debug builds ([`PublicView::select`]) and shows nothing it holds.
pub fn select_class(a: &Action) -> Option<(SelectPurpose, bool)> {
    Some(match a {
        Action::Armaments(_) => (SelectPurpose::Upgrade, true),
        Action::DualWield(_) => (SelectPurpose::Duplicate, true),
        Action::Exhaust(_) => (SelectPurpose::Exhaust, false),
        Action::Discard(_) => (SelectPurpose::Discard, false),
        Action::PutOnDeck(_) | Action::DiscardPileToTopOfDeck(_) => {
            (SelectPurpose::ToDrawTop, false)
        }
        Action::Exhume(_) => (SelectPurpose::ToHand, true),
        // Liquid Memories: a grid over the discard pile itself, which holds nothing out of it.
        Action::BetterDiscardPileToHand(_) => (SelectPurpose::ToHand, false),
        Action::GamblingChip(_) => (SelectPurpose::Discard, false),
        // The card choices (CARD_CHOICE): the reward cards are the screen's own, in no pile.
        Action::Codex(_) | Action::Discovery(_) | Action::ChooseOneColorless(_) => {
            (SelectPurpose::Choose, false)
        }
        // Forethought: hand cards to the bottom of the draw pile (schema 1.9; 1.8 said TO_DRAW_TOP).
        Action::Forethought(_) => (SelectPurpose::ToDrawBottom, false),
        // Secret Technique, Secret Weapon: a grid over the draw pile's skills or attacks (a group
        // that is no pile; its cards stay in the draw pile, held by nothing else).
        Action::SkillFromDeckToHand(_) | Action::AttackFromDeckToHand(_) => {
            (SelectPurpose::ToHand, false)
        }
        // Scry: a grid over the draw pile's top cards (a group that is no pile; its cards stay
        // in the draw pile until the confirm); each pick is a card to discard, and the others
        // stay on top in their order: the purpose SCRY (schema 2.0; DISCARD until 1.26), whose
        // GRID rows are one per shown card with its position ([`GridView::top_first`]).
        Action::Scry(_) => (SelectPurpose::Scry, false),
        // The other characters' openers (the multi-character port's step S9: the leaf actions
        // registered by its stub pass whose Java opens a select screen, the `suspend` rows of
        // tools/scaffold/calls.json and ChooseOneAction). None is ported yet; each arm reads the
        // Java's `update` (J:actions/...):
        // Seek (common/BetterDrawPileToHandAction.java:62-69): a grid over a temporary group of
        // the draw pile's cards, as Secret Weapon's; the picks go to the hand.
        Action::BetterDrawPileToHand(_) => (SelectPurpose::ToHand, false),
        // Meditate (watcher/MeditateAction.java:50-57): a grid over the discard pile itself; the
        // picks go to the hand (and are retained), as Liquid Memories'.
        Action::Meditate(_) => (SelectPurpose::ToHand, false),
        // Recycle (defect/RecycleAction.java:39): a hand card exhausted for its cost in energy.
        Action::Recycle(_) => (SelectPurpose::Exhaust, false),
        // Setup (unique/SetupAction.java:36): a hand card to the top of the draw pile.
        Action::Setup(_) => (SelectPurpose::ToDrawTop, false),
        // Nightmare (unique/NightmareAction.java:37): a hand card whose copies NightmarePower
        // adds next turn; the card itself goes back to the hand. DUPLICATE, Dual Wield's.
        Action::Nightmare(_) => (SelectPurpose::Duplicate, false),
        // Well-Laid Plans (unique/RetainCardsAction.java:23, opened by RetainCardsPower at the
        // turn's end): hand cards retained. Its source is the power (schema 2.0, POWER:
        // [`PublicView::select`]'s origin; NONE until 1.26).
        Action::RetainCards(_) => (SelectPurpose::Retain, false),
        // Omniscience (watcher/OmniscienceAction.java:38): a grid over a temporary group of the
        // draw pile's cards; the pick is played twice and exhausted: the purpose PLAY (schema
        // 2.0; CHOOSE until 1.26).
        Action::Omniscience(_) => (SelectPurpose::Play, false),
        // Foreign Influence (watcher/ForeignInfluenceAction.java:26, `customCombatOpen`) and Wish
        // and the Stance Potion (watcher/ChooseOneAction.java:20, `chooseOneOpen`): a card choice
        // over cards of the screen's own, in no pile, as Discovery's.
        Action::ForeignInfluence(_) | Action::ChooseOne(_) => (SelectPurpose::Choose, false),
        _ => return None,
    })
}

/// `schema::E_ROOM_SYMBOL` codes (positions in its `values`; a test checks them).
pub const ROOM_SYMBOL_NONE: i32 = 0;
pub const ROOM_SYMBOL_MONSTER: i32 = 1;
pub const ROOM_SYMBOL_ELITE: i32 = 2;
pub const ROOM_SYMBOL_REST: i32 = 3;
pub const ROOM_SYMBOL_SHOP: i32 = 4;
pub const ROOM_SYMBOL_TREASURE: i32 = 5;
pub const ROOM_SYMBOL_EVENT: i32 = 6;
pub const ROOM_SYMBOL_BOSS: i32 = 7;
/// The burning elite's node (schema 1.16): an ELITE node with the emerald key ([`node_symbol`]).
pub const ROOM_SYMBOL_EMERALD: i32 = 8;

/// A room class's map symbol code (`getMapSymbol`; `RoomClass::map_symbol`): NONE for Neow's
/// room and an empty room, which have none; the boss treasure room shares the treasure symbol.
pub fn room_symbol_code(class: RoomClass) -> i32 {
    match class {
        RoomClass::None => ROOM_SYMBOL_NONE,
        RoomClass::MonsterRoom => ROOM_SYMBOL_MONSTER,
        RoomClass::MonsterRoomElite => ROOM_SYMBOL_ELITE,
        RoomClass::MonsterRoomBoss => ROOM_SYMBOL_BOSS,
        RoomClass::RestRoom => ROOM_SYMBOL_REST,
        RoomClass::ShopRoom => ROOM_SYMBOL_SHOP,
        RoomClass::TreasureRoom | RoomClass::TreasureRoomBoss => ROOM_SYMBOL_TREASURE,
        RoomClass::EventRoom => ROOM_SYMBOL_EVENT,
        // The VictoryRoom (M5) has no map symbol; no decision is taken in it but SpireHeart's on
        // the way into Act 4 (the final act); the TrueVictoryRoom (Act 4) ends the run at its
        // entry.
        RoomClass::NeowRoom
        | RoomClass::EmptyRoom
        | RoomClass::VictoryRoom
        | RoomClass::TrueVictoryRoom => ROOM_SYMBOL_NONE,
    }
}

/// The map symbol of node `n` (the `map` table's `symbol`, a MAP option's `p2`): its room's
/// ([`room_symbol_code`]), or EMERALD for the burning elite's node (schema 1.16): with the final
/// act available a node `setEmeraldElite` marked (`hasEmeraldKey`, only ever an elite node,
/// J:dungeons/AbstractDungeon.java:544-558) burns on the map for the rest of the act, the key
/// taken or not (`MapRoomNode.updateEmerald`/`renderEmeraldVfx` read only those two,
/// J:map/MapRoomNode.java:327-328, 551-552). `scalars.room_kind` stays the room's (ELITE in that
/// fight).
pub fn node_symbol(g: &Game, n: &MapRoomNode) -> i32 {
    match n.room {
        None => ROOM_SYMBOL_NONE,
        Some(_) if g.final_act.available && n.has_emerald_key => ROOM_SYMBOL_EMERALD,
        Some(room) => room_symbol_code(room),
    }
}

/// The grid cells the map writer's bitsets cover: `y * MAP_WIDTH + x` below 128.
const GRID_CELLS: i32 = u128::BITS as i32;

/// The cell of coordinates `(x, y)` with `0 <= x < MAP_WIDTH` and `0 <= y`, below
/// [`GRID_CELLS`]; `None` for any other (no arithmetic on them: a path entry is any i32). Cells
/// are distinct for distinct coordinates, so a bitset of cells answers "are these coordinates
/// among those" exactly for the coordinates that have a cell.
fn grid_cell(x: i32, y: i32) -> Option<u32> {
    if !(0..MAP_WIDTH).contains(&x) || !(0..=GRID_CELLS / MAP_WIDTH).contains(&y) {
        return None;
    }
    let i = y * MAP_WIDTH + x;
    (i < GRID_CELLS).then_some(i as u32)
}

/// Whether bitset `set` holds the cell of `(x, y)` ([`grid_cell`]; false for coordinates without
/// one).
fn grid_has(set: u128, x: i32, y: i32) -> bool {
    grid_cell(x, y).is_some_and(|i| set >> i & 1 != 0)
}

/// The cells of `g`'s grid holding a boss room, by grid position (`DungeonMap::get`'s); `None` for
/// a grid the map writer's bitsets do not cover: wider than `MAP_WIDTH`, over [`GRID_CELLS`]
/// cells, ragged, or holding a node whose coordinates are not its position. Every grid the engine
/// builds is covered (`DungeonMap::with_nodes`: 7 columns, 15 rows, 105 cells; TheEnding's 5
/// rows), and then each node's cell is its position's.
#[cold]
#[inline(never)]
fn grid_boss_cells(g: &Game) -> Option<u128> {
    let (h, w) = (g.map.height(), g.map.width());
    if w > MAP_WIDTH || h * MAP_WIDTH > GRID_CELLS {
        return None;
    }
    let mut boss = 0u128;
    for (y, row) in g.map.rows().iter().enumerate() {
        if row.len() as i32 != w {
            return None;
        }
        for (x, n) in row.iter().enumerate() {
            if (n.x, n.y) != (x as i32, y as i32) {
                return None;
            }
            if n.room == Some(RoomClass::MonsterRoomBoss) {
                boss |= 1 << (y as i32 * MAP_WIDTH + x as i32);
            }
        }
    }
    Some(boss)
}

/// [`grid_boss_cells`] of a grid a [`GridEntry`] covers: one the bitsets cover whose cells are
/// all among the table's grid rows ([`GRID_NODE_CELLS`]); `None` for any other, whose table is
/// written node by node.
fn covered_boss_cells(g: &Game) -> Option<u128> {
    if g.map.height() * MAP_WIDTH > GRID_NODE_CELLS as i32 {
        return None;
    }
    grid_boss_cells(g)
}

/// A grid node the map writer calls `f` for (a room and edges) as the `map` table shows it, less
/// what moves while the grid stands (the path, the current node, Wing Boots, the final act's
/// availability): a function of the grid alone, so [`MapCache`] keeps it while it holds the grid.
#[derive(Clone, Copy, Debug)]
struct GridNode {
    x: i32,
    y: i32,
    /// The room's symbol ([`room_symbol_code`]); EMERALD instead while `emerald` and the final act
    /// is available ([`node_symbol`]).
    symbol: i32,
    emerald: bool,
    /// The drawn edges ([`MapNodePublic::edges`]).
    edges: u8,
    taken: bool,
}

impl GridNode {
    /// An unfilled cell's ([`GridEntry`]).
    const NONE: GridNode = GridNode {
        x: 0,
        y: 0,
        symbol: 0,
        emerald: false,
        edges: 0,
        taken: false,
    };

    /// Node `n` of `g`'s grid (one [`grid_boss_cells`] covers, its boss cells `boss`), or `None`
    /// for a node the writer skips (no room or no edges): the scans' edge bits, with the boss
    /// test on the destination's cell (in the grid: `DungeonMap::get`'s node there).
    fn of(g: &Game, n: &MapRoomNode, boss: u128) -> Option<GridNode> {
        let room = n.room?;
        if !n.has_edges() {
            return None;
        }
        let (h, w) = (g.map.height(), g.map.width());
        let mut edges = 0u8;
        for e in n.edges() {
            let d = e.dst_x - n.x;
            let in_grid = (0..w).contains(&e.dst_x) && (0..h).contains(&e.dst_y);
            if e.dst_y == n.y + 1
                && (-1..=1).contains(&d)
                && !(in_grid && grid_has(boss, e.dst_x, e.dst_y))
            {
                edges |= 1 << (d + 1);
            }
        }
        Some(GridNode {
            x: n.x,
            y: n.y,
            symbol: room_symbol_code(room),
            emerald: n.has_emerald_key,
            edges,
            taken: n.taken,
        })
    }
}

/// What the map writer reads per call besides the grid's nodes, as bitsets over the cells
/// ([`grid_cell`]): the path's cells (the scans' `on_path`), the current node's edge destinations
/// and their rows (`is_connected_to`, `winged_is_connected_to`; rows below 64), Wing Boots'
/// charge, the final act's availability and whether the act's first room was chosen.
struct MapDyn {
    path: u128,
    to: u128,
    to_rows: u64,
    wing: bool,
    final_act: bool,
    first_room_chosen: bool,
    current: (i32, i32),
}

impl MapDyn {
    fn of(g: &Game) -> MapDyn {
        let mut path = 0u128;
        for (&px, &py) in g.path_x.iter().zip(&g.path_y) {
            if let Some(i) = grid_cell(px, py) {
                path |= 1 << i;
            }
        }
        let (cx, cy) = g.curr_map_node;
        let (mut to, mut to_rows) = (0u128, 0u64);
        if let Some(c) = g.map.get(cx, cy) {
            for e in c.edges() {
                if let Some(i) = grid_cell(e.dst_x, e.dst_y) {
                    to |= 1 << i;
                }
                if (0..64).contains(&e.dst_y) {
                    to_rows |= 1 << e.dst_y;
                }
            }
        }
        MapDyn {
            path,
            to,
            to_rows,
            // `winged_is_connected_to`'s relic test, the same for every node.
            wing: sts_engine::characters::abstract_player::get_relic(g, RelicId::WingedGreaves)
                .is_some_and(|i| g.player.relics[i].counter > 0),
            final_act: g.final_act.available,
            first_room_chosen: g.first_room_chosen,
            current: (cx, cy),
        }
    }

    /// The call for node `n` (whose coordinates have a cell: [`grid_boss_cells`]).
    fn public(&self, n: &GridNode) -> MapNodePublic {
        let reachable = if !self.first_room_chosen {
            n.y == 0
        } else {
            grid_has(self.to, n.x, n.y)
                || (self.wing && (0..64).contains(&n.y) && self.to_rows >> n.y & 1 != 0)
        };
        MapNodePublic {
            row: (n.y * MAP_WIDTH + n.x) as usize,
            symbol: if self.final_act && n.emerald {
                ROOM_SYMBOL_EMERALD
            } else {
                n.symbol
            },
            edges: n.edges,
            visited: n.taken || grid_has(self.path, n.x, n.y),
            current: self.current == (n.x, n.y),
            reachable,
        }
    }
}

/// Writes one `map` table row (`dyn` bits 0/1/2 = visited / current / reachable): the encoder's
/// writer of [`PublicView::for_each_map_node`]'s calls, and [`MapCache`]'s.
pub fn put_map_row(map: &mut [u8], n: &MapNodePublic) {
    debug_assert!(n.row < MAP_ROWS);
    let x = &mut map[n.row * MAP_COLS..(n.row + 1) * MAP_COLS];
    x[mp::SYMBOL] = n.symbol.clamp(0, u8::MAX as i32) as u8;
    x[mp::EDGES] = n.edges;
    x[mp::DYN] = n.visited as u8 | (n.current as u8) << 1 | (n.reachable as u8) << 2;
}

/// The grids a [`MapCache`] keeps.
const MAP_CACHE_GRIDS: usize = 8;

/// The cells of row 0 (`y = 0`, every `x`).
const ROW0_CELLS: u128 = (1 << MAP_WIDTH) - 1;

/// The cells of a grid a [`MapCache`] covers: the table's grid rows (the boss row apart).
const GRID_NODE_CELLS: usize = MAP_ROWS - 1;

/// One grid's part of the `map` table ([`MapCache`]): its nodes ([`GridNode`], by cell), the
/// cells they sit on, and the table with each node's row as it reads while nothing moves
/// (`visited` its `taken`, not current, not reachable, its room's symbol), every other row zero.
/// Fixed arrays: a [`MapCache`] makes its entries once, so writing a table never allocates.
#[derive(Clone, Debug)]
struct GridEntry {
    /// A weak reference to the grid: the reason its nodes cannot change while a game holds it and
    /// its address cannot be another grid's ([`MapCache`]); `None` for an entry not filled yet.
    held: Option<Weak<Vec<Vec<MapRoomNode>>>>,
    /// Per cell in `listed`, its node.
    nodes: [GridNode; GRID_NODE_CELLS],
    /// The cells holding a node, the ones holding a node with the emerald key, and the taken ones.
    listed: u128,
    emerald: u128,
    taken: u128,
    table: [u8; MAP_ROWS * MAP_COLS],
}

impl Default for GridEntry {
    fn default() -> Self {
        GridEntry {
            held: None,
            nodes: [GridNode::NONE; GRID_NODE_CELLS],
            listed: 0,
            emerald: 0,
            taken: 0,
            table: [0; MAP_ROWS * MAP_COLS],
        }
    }
}

impl GridEntry {
    /// The table for `g` (whose grid is this entry's): the entry's table, then each node whose
    /// row can read otherwise written again from its [`MapDyn::public`] call: the path's cells not
    /// taken (a taken node reads visited already), the current node, the reachable ones, and the
    /// emerald nodes while the final act is available. Every other node's call equals its row in
    /// the entry's table (its dynamic bits all 0, its symbol its room's), so the table is the one
    /// [`PublicView::for_each_map_node`] writes, the boss node's row aside (0 here; the caller
    /// writes it, last, as there).
    fn write(&self, g: &Game, map: &mut [u8]) {
        map.copy_from_slice(&self.table);
        let d = MapDyn::of(g);
        let mut touched = d.path & !self.taken;
        if let Some(c) = grid_cell(d.current.0, d.current.1) {
            touched |= 1 << c;
        }
        if !d.first_room_chosen {
            touched |= ROW0_CELLS;
        } else {
            touched |= d.to;
            if d.wing {
                let mut rows = d.to_rows;
                while rows != 0 {
                    let y = rows.trailing_zeros() as i32;
                    rows &= rows - 1;
                    if y * MAP_WIDTH < GRID_CELLS {
                        touched |= ROW0_CELLS << (y * MAP_WIDTH);
                    }
                }
            }
        }
        if d.final_act {
            touched |= self.emerald;
        }
        let mut cells = touched & self.listed;
        while cells != 0 {
            let c = cells.trailing_zeros() as usize;
            cells &= cells - 1;
            put_map_row(map, &d.public(&self.nodes[c]));
        }
    }

    /// Fills the entry from `g`'s grid (covered: `boss` its boss cells, [`grid_boss_cells`],
    /// and at most [`GRID_NODE_CELLS`] cells).
    #[cold]
    #[inline(never)]
    fn fill(&mut self, g: &Game, boss: u128) {
        self.held = Some(Arc::downgrade(g.map.grid()));
        (self.listed, self.emerald, self.taken) = (0, 0, 0);
        self.table = [0; MAP_ROWS * MAP_COLS];
        for row in g.map.rows() {
            for n in row {
                let Some(gn) = GridNode::of(g, n, boss) else {
                    continue;
                };
                // A covered grid's node sits on its own cell, one of the table's grid rows.
                let c = grid_cell(gn.x, gn.y).expect("a covered grid's cell") as usize;
                self.nodes[c] = gn;
                self.listed |= 1 << c;
                if gn.emerald {
                    self.emerald |= 1 << c;
                }
                if gn.taken {
                    self.taken |= 1 << c;
                }
                put_map_row(
                    &mut self.table,
                    &MapNodePublic {
                        row: c,
                        symbol: gn.symbol,
                        edges: gn.edges,
                        visited: gn.taken,
                        current: false,
                        reachable: false,
                    },
                );
            }
        }
    }
}

/// The `map` table's grid part for the last grids the search pool's encode wrote
/// ([`PublicView::write_map_table_cached`], round-robin over `MAP_CACHE_GRIDS`: a worker
/// thread's leaves mostly share their root's grid). **Exact by a weak reference**: the engine's
/// grid is shared copy-on-write (an `Arc`, `DungeonMap::grid`, changed only through
/// `DungeonMap::row_mut`/`node_mut`, i.e. `Arc::make_mut`), and an entry keeps a `Weak` of it.
/// While a `Weak` exists `make_mut` never changes the grid in place: it clones a grid other games
/// share and moves a grid one game owns to a new allocation (the 24-byte `Vec` header, no deep
/// copy), so every game still holding the entry's `Arc` reads the nodes the entry was filled
/// from; and the allocation (its address) lives as long as the `Weak`, so no other grid has it. A
/// game's grid is an entry's exactly when their `Arc`s are the same allocation (`Arc::as_ptr`, a
/// read of the game's own `DungeonMap`: no grid's shared header, whose line holds the reference
/// counts other threads move as they copy pool slots). Everything else the table reads (the path,
/// the current node, Wing Boots, the final act's availability, the first room) is read per call
/// (`GridEntry::write`). The entries are made with the cache (about 16 KB), so a lookup or a
/// fill allocates nothing.
#[derive(Debug)]
pub struct MapCache {
    /// Per entry, its grid's address (`Arc::as_ptr`; 0 for an entry not filled): the keys
    /// together, so a lookup reads one line of its own.
    keys: [usize; MAP_CACHE_GRIDS],
    grids: [GridEntry; MAP_CACHE_GRIDS],
    next: usize,
}

impl Default for MapCache {
    fn default() -> Self {
        MapCache {
            keys: [0; MAP_CACHE_GRIDS],
            grids: std::array::from_fn(|_| GridEntry::default()),
            next: 0,
        }
    }
}

impl MapCache {
    /// The entry of `g`'s grid (non-empty), filled on a miss; `None` for a grid the entries do not
    /// cover ([`grid_boss_cells`], and at most [`GRID_NODE_CELLS`] cells), whose table the caller
    /// writes node by node.
    fn grid(&mut self, g: &Game) -> Option<&GridEntry> {
        debug_assert!(!g.map.is_empty());
        // A grid's `Arc` is an allocation: never 0, an unfilled entry's key.
        let key = Arc::as_ptr(g.map.grid()) as usize;
        if let Some(i) = self.keys.iter().position(|&k| k == key) {
            return Some(&self.grids[i]);
        }
        let boss = covered_boss_cells(g)?;
        let i = self.next;
        self.next = (i + 1) % MAP_CACHE_GRIDS;
        // No key while the entry is refilled: the fill drops the old grid's `Weak` first, so a
        // key left standing through a panic would name an address another grid may take.
        self.keys[i] = 0;
        self.grids[i].fill(g, boss);
        self.keys[i] = key;
        Some(&self.grids[i])
    }
}

/// The `map` table's grid part for one env's own grid ([`PublicView::write_map_table_env`]: a
/// ring env's encode, `EncodeScratch`): the one [`GridEntry`] of the grid the env's game held at
/// its last row, **exact by the same weak reference** as a [`MapCache`] entry (its docs): while
/// the entry's `Weak` lives the grid it was filled from never changes in place and no other grid
/// has its address, so the game's grid is the entry's exactly when their `Arc`s are the same
/// allocation. An env's grid stands from one map click to the next (the click marks its node
/// taken through `DungeonMap::node_mut`, which then moves the grid to a new allocation: one small
/// allocation a click, and the next row refills the entry), so between clicks a row's table is the
/// entry's copy plus the few rows that move ([`GridEntry::write`]) instead of a walk over the
/// grid's 105 nodes and their edge lists (the fastgen profile of 2026-11-10: the walk was 28% of a
/// run env's step, each node's edges a cache miss on a game the thread last touched a call ago).
/// About 2 KB an env, made at the env's first row with a map
/// ([`PublicView::write_map_table_env`]): a lookup or a fill allocates nothing. A clone holds
/// its own `Weak` of the same grid, exact alike.
#[derive(Clone, Debug, Default)]
pub struct EnvMap {
    /// The entry's grid's address (`Arc::as_ptr`; 0 while not filled: no allocation's address).
    key: usize,
    entry: GridEntry,
}

impl EnvMap {
    /// The entry of `g`'s grid (non-empty), filled on a miss; `None` for a grid an entry does not
    /// cover ([`MapCache::grid`]'s rule), whose table the caller writes node by node.
    fn grid(&mut self, g: &Game) -> Option<&GridEntry> {
        debug_assert!(!g.map.is_empty());
        let key = Arc::as_ptr(g.map.grid()) as usize;
        if self.key == key {
            return Some(&self.entry);
        }
        let boss = covered_boss_cells(g)?;
        // No key while the entry is refilled ([`MapCache::grid`]).
        self.key = 0;
        self.entry.fill(g, boss);
        self.key = key;
        Some(&self.entry)
    }
}

thread_local! {
    /// The search pool's [`MapCache`] ([`write_map_table_per_thread`]): one per worker thread,
    /// boxed on the thread's first use (the extension module is `dlopen`ed: glibc's static TLS
    /// reserve holds a pointer, not the cache).
    static THREAD_MAPS: std::cell::RefCell<Option<Box<MapCache>>> =
        const { std::cell::RefCell::new(None) };
}

/// [`PublicView::write_map_table_cached`] through the worker thread's [`MapCache`] (a search-pool
/// slot's encode, `EncodeScratch::use_thread_paths`).
pub fn write_map_table_per_thread(v: &PublicView<'_>, map: &mut [u8]) {
    THREAD_MAPS
        .with_borrow_mut(|c| v.write_map_table_cached(c.get_or_insert_with(Box::default), map));
}
/// The public part of the final act (schema 1.16, `scalars` 48-51): whether it is available
/// (`Settings.isFinalActAvailable`: the top panel draws the three key slots, J:ui/panels/
/// TopPanel.java:1214-1290) and the keys held, each drawn in its slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FinalActPublic {
    pub available: bool,
    pub ruby: bool,
    pub emerald: bool,
    pub sapphire: bool,
}

/// A chance as an integer per mille: `round(c × 1000)` of the f32 widened to f64 (exact), half
/// away from zero (schema 1.11's `event_chance_*` columns). The `?` chances are sums of f32 steps
/// of 0.1, 0.03 and 0.02 (0.03 three times is 0.089999996), so rounding gives the nominal
/// chance (90), where truncation would show the float's drift (89).
pub fn per_mille(c: f32) -> i32 {
    (f64::from(c) * 1000.0).round() as i32
}

/// Read-only public view of a game.
#[derive(Clone, Copy)]
pub struct PublicView<'a> {
    g: &'a Game,
    /// The refreshed card values the hand and the piles show ([`super::refresh`]); `None`, or an
    /// empty list: the cached fields.
    fresh: Option<&'a Refreshed>,
    /// Runic Dome's intents shown (the research-only [`super::StsConfig::dome_intents_shown`]):
    /// Dome hides no intent ([`Self::dome_hides_intents`]). `false` in every constructor.
    dome_intents_shown: bool,
}

impl<'a> PublicView<'a> {
    /// The view with every card's cached fields (the callers that read no card values).
    pub fn new(g: &'a Game) -> PublicView<'a> {
        PublicView {
            g,
            fresh: None,
            dome_intents_shown: false,
        }
    }

    /// The view the encoder writes the observation from: the hand and the piles show `fresh`'s
    /// values ([`super::refresh`], computed at this decision on the same game).
    pub fn with_refreshed(g: &'a Game, fresh: &'a Refreshed) -> PublicView<'a> {
        PublicView {
            g,
            fresh: Some(fresh),
            dome_intents_shown: false,
        }
    }

    /// This view with Runic Dome's intents shown or not (the research-only
    /// [`super::StsConfig::dome_intents_shown`]; `false` is every constructor's view).
    pub fn with_dome_intents_shown(self, on: bool) -> PublicView<'a> {
        PublicView {
            dome_intents_shown: on,
            ..self
        }
    }

    /// Whether Runic Dome hides the monsters' intents: the relic held, unless the view shows
    /// them anyway ([`Self::with_dome_intents_shown`]). `scalars.runic_dome` writes this, so a
    /// view under the option reads as one without Dome there and in the intent columns
    /// ([`Self::monster`]).
    pub fn dome_hides_intents(&self) -> bool {
        !self.dome_intents_shown && self.has_relic(RelicId::RunicDome)
    }

    pub fn act(&self) -> i32 {
        self.g.act_num
    }

    pub fn floor(&self) -> i32 {
        self.g.floor_num
    }

    /// `AbstractDungeon.ascensionLevel`: public (the top panel shows it, J:ui/panels/
    /// TopPanel.java:1513-1530).
    pub fn ascension(&self) -> i32 {
        self.g.ascension_level
    }

    /// The final act's availability and the keys held (schema 1.16; [`FinalActPublic`]).
    pub fn final_act(&self) -> FinalActPublic {
        let f = self.g.final_act;
        FinalActPublic {
            available: f.available,
            ruby: f.ruby,
            emerald: f.emerald,
            sapphire: f.sapphire,
        }
    }

    /// While the player has Surrounded (Act 4's Shield and Spear), whether the player faces left
    /// (`flipHorizontal`: the sprite's direction on screen; schema 1.16). A monster on the side
    /// the player faces away from gets Back Attack (`applyBackAttack`, J:monsters/
    /// AbstractMonster.java:1207-1213); a targeted card or potion turns the player to its monster.
    /// `false` without Surrounded (the facing then decides nothing).
    pub fn facing_left(&self) -> bool {
        has_power(self.g, Creature::Player, PowerId::Surrounded) && self.g.player.c.flip_horizontal
    }

    pub fn player(&self) -> PlayerPublic {
        let p = &self.g.player;
        PlayerPublic {
            hp: p.c.hp,
            max_hp: p.c.max_hp,
            block: p.c.block,
            energy: p.energy,
            energy_master: p.energy_master,
            gold: p.c.gold,
            potion_slots: p.potion_slots,
            is_dead: p.c.is_dead,
        }
    }

    pub fn in_combat(&self) -> bool {
        self.g.room.phase == RoomPhase::Combat
    }

    /// Whether the episode plays out of combat (an act or a run: `stop` is `act_end` or `none`;
    /// schema 1.8, runs M5): the run's tables (`map`, `options`, the meta scalars past the combat
    /// writes) are written only then, so a combat episode's observation is what it was.
    pub fn plays_on(&self) -> bool {
        self.g.cfg.stop != Stop::CombatEnd
    }

    /// The current room's map symbol, as its `schema::E_ROOM_SYMBOL` code (the room's class is
    /// public: the map shows it): MONSTER, ELITE or BOSS for the combat rooms, EVENT for the
    /// event rooms, NONE before the first room.
    pub fn room_symbol(&self) -> i32 {
        room_symbol_code(self.g.room.class)
    }

    /// The act's boss, an encounter: `bossKey`, which every act's constructor sets to its own
    /// `bossList.get(0)` (`setBoss`, J:dungeons/AbstractDungeon.java:264, 328-357: the map's boss
    /// icon shows it) and a boss start to its encounter; `bossList.get(0)` before an act is
    /// built (`None` without one). So each act shows its own boss from its first decision. At
    /// A20 the second Act-3 boss (the head of `bossList` once the first boss's room removed its
    /// own, J:rooms/MonsterRoomBoss.java:19-22) stays hidden until `goToDoubleBoss` makes it
    /// `bossKey` (J:ui/buttons/ProceedButton.java:229-239) in the step that enters its room: the
    /// map's icon keeps showing the first boss (`goToDoubleBoss` writes `bossKey` without
    /// `setBoss`), and the monsters on screen are the second's from that step on.
    pub fn act_boss(&self) -> Option<EncounterId> {
        self.g
            .boss_key
            .or_else(|| self.g.boss_list.first().copied())
    }

    /// `ShopScreen.purgeCost` (the shop's card-removal price: 75, +25 per purge; shown by the shop).
    pub fn purge_cost(&self) -> i32 {
        self.g.purge_cost
    }

    /// The `?` room's running chances (`EventHelper.MONSTER_CHANCE`, `SHOP_CHANCE`,
    /// `TREASURE_CHANCE`, J:helpers/EventHelper.java:92-194; `Game::event_chances`), each as the
    /// integer per mille of its f32, rounded to nearest (`per_mille`). Schema 1.11: public as a
    /// function of the history (they reset at an act's start and move by fixed steps at every `?`
    /// roll, whose outcome the player sees); the elite chance is left out (it moves at every roll
    /// but no roll reads it outside the DeadlyEvents mod).
    pub fn event_chances_per_mille(&self) -> [i32; 3] {
        let c = self.g.event_chances;
        [
            per_mille(c.monster),
            per_mille(c.shop),
            per_mille(c.treasure),
        ]
    }

    /// `AbstractDungeon.cardBlizzRandomizer` (`RngBundle::card_blizz_randomizer`, schema 1.11):
    /// 5 at a run's start, −1 per COMMON reward card down to −40, back to 5 on a RARE (J:dungeons/
    /// AbstractDungeon.java:1529-1596; also on a RARE of `getColorlessRewardCards`, :1503, Act 3's
    /// Sensory Stone): a function of the reward cards' rarities the player saw. Except the card
    /// rewards three openers of the reward screen draw and take off it unseen, Neow's
    /// THREE_SMALL_POTIONS, Cauldron's purchase and Calling Bell (J:neow/NeowReward.java:278-297,
    /// J:relics/Cauldron.java:20-39, J:relics/CallingBell.java:38-56): their rarities moved the
    /// counter too, so while
    /// `g.know.card_roll` records them the value shown is the public one, the counter before them
    /// moved by every COMMON shown since (`know::HiddenCardRoll::public`), the last value the
    /// player could know (the potion roll's convention, extended 2026-12-10), until a RARE makes
    /// the counter public again.
    pub fn card_blizz_randomizer(&self) -> i32 {
        match self.g.know.card_roll {
            Some(r) => r.public(),
            None => self.g.rng.card_blizz_randomizer,
        }
    }

    /// `AbstractRoom.blizzardPotionMod` (`RngBundle::blizzard_potion_mod`, schema 1.11): 0 at an
    /// act's start, +10 per potion roll without a drop, −10 per drop (J:rooms/AbstractRoom.java:
    /// 669-700): a function of the reward screens the player saw. Except one roll: Colosseum's
    /// first fight rolls with `rewardAllowed` false and never shows the result, so the value shown
    /// is the mod minus that roll's ±10 (`g.know.potion_roll`), the last value the player could
    /// know (the user's convention, 2026-10-06), until the next act's start zeroes the mod.
    pub fn blizzard_potion_mod(&self) -> i32 {
        let hidden = self.g.know.potion_roll.map_or(0, |r| r.delta);
        self.g.rng.blizzard_potion_mod.wrapping_sub(hidden)
    }

    /// The master deck as a multiset (out of combat: the deck's DECK rows).
    pub fn deck(&self) -> DeckView<'a> {
        DeckView { g: self.g }
    }

    /// Calls `f` for every node of the act's map that has a room and lies on a path (a node with
    /// edges: a row-14 node on a path has the boss edge), then for the boss node (row
    /// `MAP_ROWS - 1`). Nothing before an act is built. The map screen draws and updates only
    /// these (`visibleMapNodes`, J:screens/DungeonMapScreen.java:86-90, 263-272): the edge-less
    /// nodes that `assignRowAsRoomType` gives a room on rows 0, 8 and 14 are not shown, and not
    /// reachable even with Wing Boots charged (`dungeon_map_screen::legal`).
    ///
    /// **TheEnding** (Act 4, schema 1.16; J:dungeons/TheEnding.java:65-134): a 5x7 grid whose
    /// rest `(3, 0)`, shop `(3, 1)` and elite `(3, 2)` have edges (rows 3, 10 and 17 of the
    /// table); its boss `(3, 3)` and victory `(3, 4)` nodes have none, so they are not shown, and
    /// the elite's edge into the boss node is the boss edge, not drawn as a node edge (a row-14
    /// node's boss edge to `(3, 16)` is not either). The boss is the boss row as in every act,
    /// reachable from row 2 (`dungeon_map_screen::boss_row`, J:map/DungeonMap.java:61) and visited
    /// once the boss click put its row-3 path entry. Its `current` bit is `currMapNode`'s, as at
    /// Act 3's start: the act starts in the VictoryRoom the door stood in, at `(-1, 15)`.
    pub fn for_each_map_node(&self, mut f: impl FnMut(MapNodePublic)) {
        let g = self.g;
        if g.map.is_empty() {
            return;
        }
        let (cx, cy) = g.curr_map_node;
        let on_path = |x: i32, y: i32| {
            g.path_x
                .iter()
                .zip(&g.path_y)
                .any(|(&px, &py)| (px, py) == (x, y))
        };
        for row in g.map.rows() {
            for n in row {
                if n.room.is_none() || !n.has_edges() {
                    continue;
                }
                let mut edges = 0u8;
                for e in n.edges() {
                    // Edges up to the next row only: a row-14 node's boss edge (to (3, 16)) is
                    // none of the three, and TheEnding's elite's edge into the grid's boss node
                    // is its boss edge (no grid node of Acts 1-3 holds a boss room).
                    let d = e.dst_x - n.x;
                    let to_boss = g
                        .map
                        .get(e.dst_x, e.dst_y)
                        .is_some_and(|t| t.room == Some(RoomClass::MonsterRoomBoss));
                    if e.dst_y == n.y + 1 && (-1..=1).contains(&d) && !to_boss {
                        edges |= 1 << (d + 1);
                    }
                }
                let reachable = if !g.first_room_chosen {
                    n.y == 0
                } else {
                    g.map
                        .get(cx, cy)
                        .is_some_and(|c| c.is_connected_to(n.x, n.y))
                        || winged_is_connected_to(g, cx, cy, n.y)
                };
                f(MapNodePublic {
                    row: (n.y * MAP_WIDTH + n.x) as usize,
                    symbol: node_symbol(g, n),
                    edges,
                    visited: n.taken || on_path(n.x, n.y),
                    current: (cx, cy) == (n.x, n.y),
                    reachable,
                });
            }
        }
        f(self.boss_map_node());
    }

    /// [`Self::for_each_map_node`]'s last call, the boss node's (`new MapRoomNode(-1, 15)`):
    /// reached from row 14 (row 2 in TheEnding); the boss click pushes a path entry one row above
    /// the current node's (row 15; row 3 in TheEnding, whose grid node there, the boss room's, no
    /// click reaches).
    fn boss_map_node(&self) -> MapNodePublic {
        let g = self.g;
        let boss_y = if g.act_num == 4 {
            sts_engine::dungeons::the_ending::MAP_ROWS - 2
        } else {
            MAP_HEIGHT
        };
        MapNodePublic {
            row: MAP_ROWS - 1,
            symbol: ROOM_SYMBOL_BOSS,
            edges: 0,
            visited: g.path_y.contains(&boss_y),
            current: g.curr_map_node == BOSS_NODE,
            reachable: dungeon_map_screen::boss_row(g),
        }
    }

    /// The `map` table as [`Self::for_each_map_node`] writes it into a zeroed table through
    /// [`put_map_row`] (every byte of `map`, whatever it held), with the grid's part from `cache`
    /// ([`MapCache`]): the search pool's encode ([`write_map_table_per_thread`]), where
    /// consecutive leaves mostly share their root's grid, and writing the map node by node cost
    /// ~1-3 us a row.
    pub fn write_map_table_cached(&self, cache: &mut MapCache, map: &mut [u8]) {
        let g = self.g;
        let entry = (!g.map.is_empty()).then(|| cache.grid(g)).flatten();
        self.write_map_table_from(entry, map);
    }

    /// [`Self::write_map_table_cached`] with the env's own entry ([`EnvMap`], made here at the
    /// env's first map: one allocation an env): a ring env's encode. The same table, every byte
    /// of `map` written.
    pub fn write_map_table_env(&self, cache: &mut Option<Box<EnvMap>>, map: &mut [u8]) {
        let g = self.g;
        let entry = if g.map.is_empty() {
            None
        } else {
            cache.get_or_insert_with(Box::default).grid(g)
        };
        self.write_map_table_from(entry, map);
    }

    /// The `map` table from the grid's entry, or node by node without one (an empty map, a grid
    /// no entry covers).
    fn write_map_table_from(&self, entry: Option<&GridEntry>, map: &mut [u8]) {
        match entry {
            Some(e) => e.write(self.g, map),
            None => {
                map.fill(0);
                self.for_each_map_node(|n| put_map_row(map, &n));
                return;
            }
        }
        put_map_row(map, &self.boss_map_node());
    }

    /// The `map` table row of the node the player stands on (`paths` row 0, schema 1.19): the
    /// grid row of `currMapNode`, or the boss row (`MAP_ROWS - 1`) from the boss click until the
    /// next act's first map click; `None` before the act's first map click (`firstRoomChosen`
    /// false: Neow, every act's start). TheBeyond and TheEnding keep the previous act's boss node
    /// as `currMapNode` until that click (the `map` table's boss row shows it current, a quirk
    /// of 1.16): `paths` shows no node there, as at Act 2's start (`(0, -1)`, no node); since
    /// schema 1.26 its row 0 is the root there ([`Self::at_map_root`]). A spec started in a room
    /// (the node rule) has chosen its first room.
    pub fn current_map_row(&self) -> Option<usize> {
        let g = self.g;
        if !g.first_room_chosen || g.map.is_empty() {
            return None;
        }
        let (cx, cy) = g.curr_map_node;
        if (cx, cy) == BOSS_NODE {
            return Some(MAP_ROWS - 1);
        }
        g.map
            .get(cx, cy)
            .filter(|n| n.room.is_some() && n.has_edges())
            .map(|_| (cy * MAP_WIDTH + cx) as usize)
    }

    /// Whether the player stands before the act's first row (`paths` row 0 is the root, schema
    /// 1.26; docs/research/2026-11-11-map-route-spec.md §2.3): the act's map exists and its first
    /// room is not chosen (`firstRoomChosen` false: Neow's decisions, every act's first map
    /// screen). Not between a boss and the next act's map: the boss click chose a room, and the
    /// next act's dungeon (its map, `firstRoomChosen` false again) is built by the step that
    /// leaves the act, so until then [`Self::current_map_row`] is the boss node.
    pub fn at_map_root(&self) -> bool {
        let g = self.g;
        !g.first_room_chosen && !g.map.is_empty()
    }

    /// The next-room bags (`bags`, schema 1.19; the spec's §2.2): the public distributions of the
    /// encounter the next MONSTER and ELITE room would start, the next `?` room's outcome and the
    /// event an EVENT outcome would start (`sts_engine::next_rooms::next_room_bags`, a function
    /// of the public state and history alone: the lists' handed-out entries, never their unseen
    /// tails; the engine's `tests/it/next_rooms.rs` checks it against the determinizer), through
    /// the encoder's exact cache ([`super::bags`]).
    pub fn next_room_bags<'c>(
        &self,
        cache: &'c mut super::bags::BagsCache,
    ) -> &'c sts_engine::next_rooms::NextRoomBags {
        cache.bags(self.g)
    }

    /// The room's event (`room.event`: an event room's, Neow's), as its `E_event` code (the id +
    /// 1); 0 in every other room.
    pub fn event_id(&self) -> i32 {
        self.g
            .room
            .event
            .as_deref()
            .map_or(0, |e| e.id.index() as i32 + 1)
    }

    /// The event's page (`scalars.event_screen`): the class's own `screenNum` where the class
    /// redeclares the field (every such class: Neow; Scrap Ooze, Mushrooms, Golden Idol; Addict,
    /// Drug Dealer, Ghosts, Nest, The Library, Vampires; Moai Head, Winding Halls; Accursed
    /// Blacksmith, Duplicator, the Fountain, N'loth), else `AbstractEvent.screenNum` (99 on the
    /// base proceed screen); 0 without an event. Public: the dialog shows the page.
    pub fn event_screen(&self) -> i32 {
        let Some(e) = self.g.room.event.as_deref() else {
            return 0;
        };
        match &e.data {
            EventData::Neow(f) => f.screen_num,
            EventData::ScrapOoze(f) => f.screen_num,
            EventData::Mushrooms(f) => f.screen_num,
            EventData::GoldenIdol(f) => f.screen_num,
            EventData::Addict(f) => f.screen_num,
            EventData::DrugDealer(f) => f.screen_num,
            EventData::Ghosts(f) => f.screen_num,
            EventData::Nest(f) => f.screen_num,
            EventData::TheLibrary(f) => f.screen_num,
            EventData::Vampires(f) => f.screen_num,
            EventData::TheMoaiHead(f) => f.screen_num,
            EventData::WindingHalls(f) => f.screen_num,
            EventData::AccursedBlacksmith(f) => f.screen_num,
            EventData::Duplicator(f) => f.screen_num,
            EventData::FountainOfCleansing(f) => f.screen_num,
            EventData::Nloth(f) => f.screen_num,
            _ => e.screen_num,
        }
    }

    /// Calls `f` for every option of a decision of `kind`, in the order of its `opt i` inputs
    /// ([`OptionPublic`]): row i is `opt i`. `scratch` holds the engine's event option rows
    /// (cleared first; allocation-free with capacity). Nothing for the combat kinds.
    pub fn for_each_option(
        &self,
        kind: EngineKind,
        scratch: &mut Vec<OptionRow>,
        mut f: impl FnMut(OptionPublic),
    ) {
        let g = self.g;
        let row = |kind: i32, content_id: i32, p: [i32; 7]| OptionPublic {
            kind,
            content_id,
            p,
            ref_row: 0,
        };
        match kind {
            // The clickable nodes in the map's order (`Decisions.map`; `dungeon_map_screen::legal`)
            // while the map screen is up; a done room's MAP decision (Proceed alone) has no
            // option (`input::screen_inputs`).
            EngineKind::Map if g.ui.screen != CurrentScreen::Map => {}
            EngineKind::Map => dungeon_map_screen::legal(g, |c| {
                let (x, y, symbol, map_row) = match c {
                    MapClick::Boss => (BOSS_NODE.0, BOSS_NODE.1, ROOM_SYMBOL_BOSS, MAP_ROWS - 1),
                    MapClick::Node(x, y) => {
                        let symbol = g
                            .map
                            .get(x, y)
                            .map_or(ROOM_SYMBOL_NONE, |n| node_symbol(g, n));
                        (x, y, symbol, (y * MAP_WIDTH + x) as usize)
                    }
                };
                f(OptionPublic {
                    kind: OPTION_KIND_MAP,
                    content_id: 0,
                    p: [x, y, symbol, 0, 0, 0, 0],
                    ref_row: map_row as i32,
                })
            }),
            // Every item of the reward screen's list, claimable or not (`opt i` is item i).
            EngineKind::CombatReward => {
                let items = &g.ui.combat_reward.rewards;
                for it in items {
                    let mut p = [0i32; 7];
                    // The key-pair partner (schema 1.16): the screen's item that copies the room
                    // item `relicLink` names (the canonical dump's `relic_link` on the screen's
                    // list), as its `opt` row + 1.
                    if let Some(l) = it.relic_link {
                        p[3] = items
                            .iter()
                            .rposition(|o| o.room_slot == Some(l))
                            .map_or(0, |k| k as i32 + 1);
                    }
                    match it.ty {
                        RewardType::Gold | RewardType::StolenGold => {
                            p[0] = it.gold_amt.wrapping_add(it.bonus_gold);
                        }
                        RewardType::Relic => {
                            p[1] = it.relic.as_ref().map_or(0, |r| r.id.index() as i32 + 1);
                        }
                        RewardType::Potion => {
                            p[2] = it.potion.as_ref().map_or(0, |q| q.id.index() as i32 + 1);
                        }
                        RewardType::Card | RewardType::EmeraldKey | RewardType::SapphireKey => {}
                    }
                    f(row(OPTION_KIND_REWARD, reward_type_code(it.ty), p));
                }
            }
            // The Singing Bowl button (`opt 0`), while shown.
            EngineKind::CardReward => {
                if !g.ui.card_reward.bowl_hidden {
                    f(row(OPTION_KIND_SINGING_BOWL, 0, [2, 0, 0, 0, 0, 0, 0]));
                }
            }
            EngineKind::BossRelic => {
                for r in &g.ui.boss_relic.relics {
                    f(row(OPTION_KIND_BOSS_RELIC, r.id.index() as i32 + 1, [0; 7]));
                }
            }
            // The usable options in button order (`Decisions.campfire`'s `opt i`).
            EngineKind::Campfire => {
                if let Some(c) = &g.room.campfire {
                    for (_, o) in c.usable() {
                        let heal = if o.kind == CampfireOptionKind::Rest {
                            // RestOption's text: `(int)(maxHealth * 0.3F)` (+15 with Regal
                            // Pillow), what `CampfireSleepEffect` heals.
                            let mut h = (g.player.c.max_hp as f32 * 0.3) as i32;
                            if self.has_relic(RelicId::RegalPillow) {
                                h += 15;
                            }
                            h
                        } else {
                            0
                        };
                        f(row(
                            OPTION_KIND_CAMPFIRE,
                            campfire_option_code(o.kind),
                            [heal, 0, 0, 0, 0, 0, 0],
                        ));
                    }
                }
            }
            // The closed chest (`opt 0` opens it): its class is what the room shows.
            EngineKind::Chest => {
                if let Some(c) = &g.room.chest {
                    f(row(OPTION_KIND_CHEST, chest_code(c.kind), [0; 7]));
                }
            }
            // Neow's buttons (`NeowEvent::options`: the rewards' type, drawback, slot and label
            // numbers on the blessing screen, `label` -1 elsewhere) and an event's dialog buttons
            // (`opt i` is slot i, disabled ones included: `events::legal`) with the entity their
            // text names.
            EngineKind::Neow | EngineKind::Event => {
                events::options(g, scratch);
                let event = self.event_id();
                for o in scratch.iter() {
                    let mut p = [0i32; 7];
                    let (kind, content_id) = if kind == EngineKind::Neow {
                        // The type and drawback codes (0: the intro and proceed screens' buttons);
                        // the slot; the label's two numbers.
                        let ty = usize::try_from(o.label)
                            .ok()
                            .and_then(NeowRewardType::from_index);
                        let drawback = usize::try_from(o.p[0])
                            .ok()
                            .and_then(NeowRewardDrawback::from_index);
                        p[0] = match (ty, drawback) {
                            (Some(_), Some(d)) => neow_drawback_code(d),
                            _ => 0,
                        };
                        p[1] = o.p[1];
                        p[2] = o.p[2];
                        p[3] = o.p[3];
                        (OPTION_KIND_NEOW, ty.map_or(0, neow_type_code))
                    } else {
                        p[0] = o.label;
                        p[1..4].copy_from_slice(&o.p[..3]);
                        p[4..7].copy_from_slice(&named_entity(o.names));
                        (OPTION_KIND_EVENT, event)
                    };
                    f(row(kind, content_id, p));
                }
            }
            // Match and Keep's board: the cards left on it in board order (`special_legal`
            // offers the face-down ones), their ids and upgrades once seen (`revealed`).
            EngineKind::MatchGame => {
                if let Some(EventData::MatchAndKeep(m)) = g.room.event.as_deref().map(|e| &e.data) {
                    for (i, &c) in m.cards.iter().enumerate() {
                        let revealed = m.revealed.get(i).is_some_and(|&r| r);
                        let face_up = m.flipped.get(i).is_some_and(|&d| !d);
                        let (id, upgrades) = if revealed {
                            let card = &g.cards[c];
                            (card.id.index() as i32 + 1, card.times_upgraded)
                        } else {
                            (0, 0)
                        };
                        f(row(
                            OPTION_KIND_MATCH_SLOT,
                            id,
                            [face_up as i32, upgrades, 0, 0, 0, 0, 0],
                        ));
                    }
                }
            }
            // The shop: the merchant in the room, the screen's non-card slots in the oracle's
            // order (`shop_screen::legal` counts the cards first: their rows are OFFER_SHOP card
            // rows; the purge slot is listed whether or not a purge is on offer, `p1` says which).
            EngineKind::Shop => {
                if g.ui.screen != CurrentScreen::Shop {
                    if g.room.shop.as_ref().is_some_and(|s| s.merchant.is_some()) {
                        f(row(
                            OPTION_KIND_SHOP,
                            0,
                            [g.ui.shop_screen.actual_purge_cost, 0, 0, 0, 0, 0, 0],
                        ));
                    }
                    return;
                }
                let s = &g.ui.shop_screen;
                for r in &s.relics {
                    f(row(
                        OPTION_KIND_SHOP_RELIC,
                        r.relic.id.index() as i32 + 1,
                        [r.price, 0, 0, 0, 0, 0, 0],
                    ));
                }
                for p in &s.potions {
                    f(row(
                        OPTION_KIND_SHOP_POTION,
                        p.potion.id.index() as i32 + 1,
                        [p.price, 0, 0, 0, 0, 0, 0],
                    ));
                }
                f(row(
                    OPTION_KIND_SHOP_PURGE,
                    0,
                    [s.actual_purge_cost, s.purge_available as i32, 0, 0, 0, 0, 0],
                ));
            }
            EngineKind::CombatTurn
            | EngineKind::Terminal
            | EngineKind::HandSelect
            | EngineKind::GridSelect
            | EngineKind::CardChoice
            | EngineKind::DeckSelect => {}
        }
    }

    /// Whether the shop screen is up (SHOP's screen form: the card slots are OFFER_SHOP rows,
    /// `opt i` counts them first).
    pub fn shop_screen_up(&self) -> bool {
        self.g.ui.is_screen_up && self.g.ui.screen == CurrentScreen::Shop
    }

    /// The shop screen's card slots (the colored cards, then the colorless ones: the oracle's
    /// `opt i` order), while the screen is up: `f(card, slot, price)`. Public: the screen shows
    /// them with their prices.
    pub fn for_each_shop_card(&self, mut f: impl FnMut(CardPublic, usize, i32)) {
        if !self.shop_screen_up() {
            return;
        }
        let g = self.g;
        let s = &g.ui.shop_screen;
        for (i, c) in s.colored_cards.iter().chain(&s.colorless_cards).enumerate() {
            f(CardPublic::of(&g.cards[c.card]), i, c.price);
        }
    }

    /// The shop screen's card slots (`opt 0..n` are them), 0 while the screen is not up.
    pub fn shop_card_count(&self) -> usize {
        if !self.shop_screen_up() {
            return 0;
        }
        let s = &self.g.ui.shop_screen;
        s.colored_cards.len() + s.colorless_cards.len()
    }

    /// The number of option rows of a decision of `kind` ([`Self::for_each_option`]; allocates
    /// its scratch: tests and diagnostics).
    pub fn option_count(&self, kind: EngineKind) -> usize {
        let mut n = 0;
        self.for_each_option(kind, &mut Vec::new(), |_| n += 1);
        n
    }

    pub fn has_relic(&self, id: RelicId) -> bool {
        self.g.player.relics.iter().any(|r| r.id == id)
    }

    /// Whether the player holds the power `id` (public: the powers table's player rows).
    pub fn has_power(&self, id: PowerId) -> bool {
        self.g
            .player
            .c
            .powers
            .iter()
            .any(|&p| self.g.powers[p].id == id)
    }

    /// The class the episode plays (`scalars.character`, schema 2.0): public at every decision
    /// (the player's sprite, the character's name in the top panel).
    pub fn player_class(&self) -> PlayerClass {
        self.g.player.class
    }

    /// The player's stance (`scalars.stance`, schema 2.0; `AbstractPlayer.stance`): public (the
    /// stance's aura on the player and its tooltip; it already shows through every damage
    /// number). The encoder writes it at combat decisions only (the design's scope): Java keeps
    /// the object until the next room (`resetPlayer`, J:dungeons/AbstractDungeon.java:1779-1781)
    /// and still draws it after the fight (J:characters/AbstractPlayer.java:1909), so out of
    /// combat the observation shows less than the screen, never more.
    pub fn stance(&self) -> StanceId {
        self.g.player.stance.id()
    }

    /// The orb slots in list order, slot 0 the orb evoked next (`AbstractPlayer.orbs`; the
    /// `orbs` table, schema 2.0), each as it is drawn: its class and its two numbers
    /// ([`OrbPublic`]). No slot for a class without orbs. Never an orb's random target
    /// (`getRandomMonster` at its passive or its evoke, J:orbs/Lightning.java:84) or what a
    /// later channel will bring.
    pub fn orbs(&self) -> impl ExactSizeIterator<Item = OrbPublic> + 'a {
        self.g.player.orbs.as_slice().iter().map(|o| OrbPublic {
            id: o.id,
            passive: o.passive_amount,
            evoke: o.evoke_amount,
        })
    }

    /// The type of the last card played this combat (`scalars.last_card_type`, schema 2.0;
    /// `GameActionManager.cardsPlayedThisCombat`'s last entry), `None` before the fight's first
    /// card. Public: the player saw the card played (an auto-played one too: Mayhem's, Havoc's),
    /// and Follow-Up, Crush Joints, Sash Whip and Sanctity glow when it has their type
    /// (J:cards/purple/FollowUp.java `triggerOnGlowCheck`).
    pub fn last_card_type(&self) -> Option<CardType> {
        self.g
            .am
            .cards_played_this_combat
            .last()
            .map(|&c| self.g.cards[c].card_type())
    }

    /// `GameActionManager.mantraGained` (`scalars.mantra_gained`, schema 2.0): the Mantra gained
    /// this combat, which Brilliance's text prints (J:cards/purple/Brilliance.java
    /// `applyPowers`); the Mantra power alone resets at 10.
    pub fn mantra_gained(&self) -> i32 {
        self.g.am.mantra_gained
    }

    /// The Frost orbs channelled this combat (`scalars.frost_channeled`, schema 2.0;
    /// `orbsChanneledThisCombat` counted by class): Blizzard's text prints it
    /// (J:cards/blue/Blizzard.java:43, 64).
    pub fn frost_channeled(&self) -> i32 {
        self.g.am.orbs_channeled_this_combat.of(OrbId::Frost)
    }

    /// The Lightning orbs channelled this combat (`scalars.lightning_channeled`, schema 2.0):
    /// Thunder Strike's text prints it (J:cards/blue/ThunderStrike.java:39, 58).
    pub fn lightning_channeled(&self) -> i32 {
        self.g.am.orbs_channeled_this_combat.of(OrbId::Lightning)
    }

    /// Cards played this turn (`GameActionManager.cardsPlayedThisTurn`).
    pub fn cards_played_this_turn(&self) -> i32 {
        self.g.am.cards_played_this_turn.len() as i32
    }

    /// Attacks among [`Self::cards_played_this_turn`].
    pub fn attacks_played_this_turn(&self) -> i32 {
        self.g
            .am
            .cards_played_this_turn
            .iter()
            .filter(|&&c| self.g.cards[c].card_type() == CardType::Attack)
            .count() as i32
    }

    /// `GameActionManager.totalDiscardedThisTurn`.
    pub fn discarded_this_turn(&self) -> i32 {
        self.g.am.total_discarded_this_turn
    }

    /// `GameActionManager.damageReceivedThisCombat`: damage taken through block this combat.
    pub fn damage_received_this_combat(&self) -> i32 {
        self.g.am.damage_received_this_combat
    }

    /// Cards in the master deck.
    pub fn deck_size(&self) -> i32 {
        self.g.player.master_deck.len() as i32
    }

    /// The hand, in order (hand positions are public), with the refreshed values when the view
    /// has them ([`Self::with_refreshed`]).
    pub fn hand(&self) -> impl ExactSizeIterator<Item = CardPublic> + 'a {
        let g = self.g;
        let fresh = self.fresh.map_or(&[][..], |f| &f.hand[..]);
        g.player
            .hand
            .iter()
            .enumerate()
            .map(move |(i, &c)| CardPublic::of(&g.cards[c]).refreshed(fresh.get(i)))
    }

    pub fn hand_len(&self) -> usize {
        self.g.player.hand.len()
    }

    /// `AbstractPlayer.gameHandSize` as it stands at the decision (schema 1.21's `next_draw`):
    /// `masterHandSize` (5; Snecko Eye's +2) less one while Draw Reduction is held (its application
    /// and its removal move it). It is what the next turn's start draws: the turn start queues the
    /// stack's end-of-round ReducePowerAction (J:actions/GameActionManager.java:369,
    /// J:powers/DrawReductionPower.java:33-39) and then builds `new DrawCardAction(null, gameHandSize,
    /// true)` (:403), whose amount is read there, before the reduce runs; so the turn after the
    /// stack's removal is queued still draws one less (`sts_draw::next_draw_under_draw_reduction_and_
    /// battle_trance` pins it). Public: the relics and the power are shown.
    pub fn next_draw(&self) -> i32 {
        self.g.player.game_hand_size
    }

    /// Cards in play: `player.limbo`, then `cardInUse` if it is not in limbo too, with their
    /// fields: what the play computed against its target (`sts::refresh`'s module docs).
    pub fn in_play(&self) -> impl Iterator<Item = CardPublic> + 'a {
        let g = self.g;
        let in_use = g.player.card_in_use.filter(|c| !g.player.limbo.contains(c));
        g.player
            .limbo
            .iter()
            .copied()
            .chain(in_use)
            .map(move |c| CardPublic::of(&g.cards[c]))
    }

    /// Pile `k`'s shown values (0 draw, 1 discard, 2 exhaust; [`super::refresh`]); empty when
    /// the view has none.
    fn pile_fresh(&self, k: usize) -> &'a [Vals] {
        self.fresh.map_or(&[][..], |f| f.pile(k))
    }

    /// The draw pile, as a multiset of the cards whose position is not public.
    pub fn draw_pile(&self) -> PileView<'a> {
        PileView {
            g: self.g,
            cards: &self.g.player.draw,
            shown: if self.has_relic(RelicId::FrozenEye) {
                Shown::All
            } else {
                Shown::KnownDraw
            },
            fresh: self.pile_fresh(0),
        }
    }

    pub fn discard_pile(&self) -> PileView<'a> {
        PileView {
            g: self.g,
            cards: &self.g.player.discard,
            shown: Shown::None,
            fresh: self.pile_fresh(1),
        }
    }

    pub fn exhaust_pile(&self) -> PileView<'a> {
        PileView {
            g: self.g,
            cards: &self.g.player.exhaust,
            shown: Shown::None,
            fresh: self.pile_fresh(2),
        }
    }

    /// Calls `f` for every draw-pile card whose position is public, top first, with its offset
    /// from the top (0 = the next card drawn; DESIGN §7.4): under Frozen Eye the draw pile's view
    /// shows the pile in order, so every card; otherwise the cards the player saw placed at a
    /// known spot and that nothing has moved to an unknown one since (`sts_engine::know`).
    /// [`Self::draw_pile`]'s multiset leaves these out.
    pub fn for_each_known_draw(&self, mut f: impl FnMut(CardPublic, u32)) {
        let g = self.g;
        let draw = &g.player.draw;
        let fresh = self.pile_fresh(0);
        if self.has_relic(RelicId::FrozenEye) {
            for (pos, &c) in draw.iter().rev().enumerate() {
                let i = draw.len() - 1 - pos;
                f(
                    CardPublic::of(&g.cards[c]).refreshed(fresh.get(i)),
                    pos as u32,
                );
            }
            return;
        }
        for &(c, pos) in g.know.draw.entries() {
            // The card's index in the pile (its offset from the top, when the tracker holds it
            // there); its values follow the card.
            let i = draw
                .len()
                .checked_sub(1 + pos as usize)
                .filter(|&i| draw[i] == c)
                .or_else(|| draw.iter().position(|&x| x == c));
            f(
                CardPublic::of(&g.cards[c]).refreshed(i.and_then(|i| fresh.get(i))),
                pos,
            );
        }
    }

    /// The monster target rows.
    pub fn monster_rows(&self) -> MonsterRows {
        let mut rows = MonsterRows {
            idx: [0; MAX_MONSTERS],
            n: 0,
            overflow: 0,
        };
        for (k, m) in self.g.mons.list.iter().enumerate() {
            if m.c.is_dead || m.escaped {
                continue;
            }
            if rows.n < MAX_MONSTERS {
                rows.idx[rows.n] = k;
                rows.n += 1;
            } else {
                rows.overflow += 1;
            }
        }
        rows
    }

    /// `monsters.aux0` / `aux1`: [`monster_aux`] of the monster's fields, and where Runic Dome
    /// hides the intents the value the player can know (schema 2.1): **the field as of the
    /// monster's last executed move**, without what the roll of the move it holds wrote.
    /// Champ's `forgeTimes` counts the Defensive Stances its rolls picked, the one it holds
    /// included (`getMove` raises it on that path alone, J:monsters/city/Champ.java:271-276):
    /// one less while it holds a Defensive Stance. Bronze Orb's `usedStasis` is set by the roll
    /// that picks its one Stasis (J:monsters/city/BronzeOrb.java:93-95): clear while it holds
    /// that Stasis. Both are then the same whatever the hidden move is, with or without a
    /// recorded belief (a state read in the middle of a fight), and no other field of
    /// [`monster_aux`]'s list is written by one path of a roll. (A move the monster holds at a
    /// decision is not executed yet: its turn replaces it.)
    pub fn public_aux(&self, m: &Monster) -> [i32; 2] {
        let aux = monster_aux(&m.ai);
        if !self.dome_hides_intents() {
            return aux;
        }
        let holds = |byte: i8| m.move_.is_some_and(|mv| mv.next_move == byte);
        match &m.ai {
            MonsterAi::Champ(f) => [aux[0], f.forge_times - holds(CHAMP_DEFENSIVE_STANCE) as i32],
            MonsterAi::BronzeOrb(f) => [(f.used_stasis && !holds(BRONZE_ORB_STASIS)) as i32, 0],
            _ => aux,
        }
    }

    fn displayed_intent(&self, m: &Monster) -> IntentPublic {
        // (The engine's own test of a drawn intent, which its "seen" rule for a rolled base
        // damage and the determinizer ask too: not dying, dead or escaping, in combat, the
        // player alive.)
        let drawn = sts_engine::monsters::abstract_monster::intent_drawn_but_for_dome(self.g, m)
            && !self.dome_hides_intents();
        if !drawn {
            return IntentPublic {
                intent: None,
                dmg: 0,
                hits: 0,
            };
        }
        let attack = matches!(
            m.intent,
            Intent::Attack | Intent::AttackBuff | Intent::AttackDebuff | Intent::AttackDefend
        );
        let (dmg, hits) = if attack {
            let hits = if m.is_multi_dmg {
                m.intent_multi_amt
            } else {
                1
            };
            (m.intent_dmg, hits)
        } else {
            (0, 0)
        };
        IntentPublic {
            intent: Some(m.intent),
            dmg,
            hits,
        }
    }

    /// The monster at Java list index `k`.
    pub fn monster(&self, k: usize) -> MonsterPublic {
        let g = self.g;
        let m = &g.mons.list[k];
        let spawn = g.mons.list.iter().filter(|o| o.r.0 < m.r.0).count();
        let last_moves = m
            .know
            .last_moves
            .map(|b| if b == -1 { None } else { MoveId::of(m.id, b) });
        let escrow = monster_escrow(m);
        MonsterPublic {
            id: m.id,
            spawn: spawn as i32,
            list_pos: k as i32,
            hp: m.c.hp,
            max_hp: m.c.max_hp,
            block: m.c.block,
            intent: self.displayed_intent(m),
            half_dead: m.c.half_dead,
            dying: m.c.is_dying,
            escaping: m.c.is_escaping,
            minion: has_power(g, Creature::Monster(m.r), PowerId::Minion),
            card_targetable: !m.c.is_dying && !m.c.is_escaping && m.c.hp > 0,
            potion_targetable: !m.c.is_dying,
            last_moves,
            turns_taken: m.know.turns_taken as i32,
            aux: self.public_aux(m),
            stolen_gold: escrow.0,
            gold_at_risk: escrow.1,
        }
    }

    /// The player's powers (`player`) or the powers of the monster at list index `k`, in list
    /// order.
    pub fn powers(&self, owner: Option<usize>) -> impl Iterator<Item = PowerPublic> + 'a {
        let g = self.g;
        let list = match owner {
            None => &g.player.c.powers,
            Some(k) => &g.mons.list[k].c.powers,
        };
        list.iter().map(move |&p| {
            let p = &g.powers[p];
            PowerPublic {
                id: p.id,
                amount: p.amount,
                amount2: power_amount2(&p.data),
                just_applied: power_just_applied(&p.data),
                power_type: p.ty,
                card: power_card(g, &p.data),
            }
        })
    }

    pub fn relics(&self) -> impl Iterator<Item = RelicPublic> + 'a {
        let in_combat = self.in_combat();
        let statics = self.g.relic_statics;
        self.g.player.relics.iter().map(move |r| RelicPublic {
            id: r.id,
            counter: r.counter,
            used_up: r.used_up,
            grayscale: r.grayscale,
            aux: relic_public_aux(r, in_combat),
            need: relic_need(r.id, &statics, in_combat),
        })
    }

    /// The Designer's chosen service (its `OptionChosen`, by Java name) while it is the room's
    /// event: public, the player pressed its button. Its removal grid removes, or removes and
    /// upgrades (schema 1.22's `act_deck`).
    pub fn designer_choice(&self) -> Option<&'static str> {
        match self.g.room.event.as_deref().map(|e| &e.data) {
            Some(EventData::Designer(f)) => f.option.map(|o| o.java_name()),
            _ => None,
        }
    }

    /// The select screen that is up, if any (a HAND_SELECT, GRID_SELECT or CARD_CHOICE
    /// decision).
    pub fn select(&self) -> Option<SelectPublic> {
        let g = self.g;
        if !self.select_screen_up() {
            return None;
        }
        if !self.in_combat() {
            return self.select_out_of_combat();
        }
        let (source, purpose) = self.select_origin();
        match g.ui.screen {
            CurrentScreen::HandSelect => {
                let s = &g.ui.hand_select;
                let min = hand_select_min(
                    s.num_cards_to_select,
                    s.any_number,
                    s.can_pick_zero,
                    s.up_to,
                );
                Some(SelectPublic {
                    screen: SelectScreen::Hand,
                    source,
                    purpose,
                    min,
                    max: s.num_cards_to_select,
                    picked: s.selected.len() as i32,
                    any_number: s.any_number,
                    can_pick_zero: min == 0,
                })
            }
            CurrentScreen::Grid => {
                let s = &g.ui.grid;
                // An any-number grid confirms from zero picks, a clarity grid from one
                // (J:screens/select/GridCardSelectScreen.java:481-489, 121-127); any other
                // combat grid closes itself at its last pick (:232-276).
                let min = if s.any_number {
                    0
                } else if s.for_clarity {
                    1
                } else {
                    s.num_cards
                };
                Some(SelectPublic {
                    screen: SelectScreen::Grid,
                    source,
                    purpose,
                    min,
                    max: s.num_cards,
                    picked: s.selected.len() as i32,
                    any_number: s.any_number,
                    can_pick_zero: min == 0,
                })
            }
            // One pick closes the screen (J:screens/CardRewardScreen.java:231-258); there is no
            // confirm button, and skipping (SKIP, while the skip button is shown) picks nothing.
            CurrentScreen::CardReward => Some(SelectPublic {
                screen: SelectScreen::Choice,
                source,
                purpose,
                min: 1,
                max: 1,
                picked: 0,
                any_number: false,
                can_pick_zero: false,
            }),
            _ => None,
        }
    }

    /// The select screen out of combat (schema 1.8): a deck grid (DECK_SELECT), whose opener is
    /// the relic whose own grid it is (schema 1.10: [`relic_grid_purpose`], in any room, with
    /// the purpose its message gives), else the room's (a rest site's Smith or Toke by the grid's
    /// purpose, an event, the shop, Neow), or a card reward's screen (CARD_REWARD: one pick
    /// closes it, the skip button picks none, as the in-combat choice).
    fn select_out_of_combat(&self) -> Option<SelectPublic> {
        let g = self.g;
        match g.ui.screen {
            CurrentScreen::Grid => {
                let s = &g.ui.grid;
                let mut purpose = if s.for_upgrade {
                    SelectPurpose::Upgrade
                } else if s.for_purge {
                    SelectPurpose::Remove
                } else if s.for_transform {
                    SelectPurpose::Transform
                } else {
                    SelectPurpose::Choose
                };
                let relic = g
                    .player
                    .relics
                    .iter()
                    .find_map(|r| relic_grid_purpose(&r.data).map(|p| (r.id, p)));
                let source = match (relic, g.room.class) {
                    (Some((id, p)), _) => {
                        purpose = p;
                        SelectSource::Relic(id)
                    }
                    (None, RoomClass::RestRoom) => SelectSource::Campfire(if s.for_purge {
                        CampfireOptionKind::Toke
                    } else {
                        CampfireOptionKind::Smith
                    }),
                    (None, RoomClass::EventRoom) => match &g.room.event {
                        Some(e) => SelectSource::Event(e.id),
                        None => SelectSource::None,
                    },
                    (None, RoomClass::ShopRoom) => SelectSource::Shop,
                    (None, RoomClass::NeowRoom) => SelectSource::Neow,
                    (None, _) => SelectSource::None,
                };
                // As the combat grid: any number confirms from zero picks, a clarity grid from
                // one, else the grid closes (or its confirmation step opens) at its last pick.
                let min = if s.any_number {
                    0
                } else if s.for_clarity {
                    1
                } else {
                    s.num_cards
                };
                Some(SelectPublic {
                    screen: SelectScreen::Deck,
                    source,
                    purpose,
                    min,
                    max: s.num_cards,
                    // A deck grid's picks, or a grid of new cards' (The Library's).
                    picked: (s.deck_selected.len() + s.selected.len()) as i32,
                    any_number: s.any_number,
                    can_pick_zero: min == 0,
                })
            }
            CurrentScreen::CardReward => Some(SelectPublic {
                screen: SelectScreen::Reward,
                source: SelectSource::None,
                purpose: SelectPurpose::Choose,
                min: 1,
                max: 1,
                picked: 0,
                any_number: false,
                can_pick_zero: false,
            }),
            _ => None,
        }
    }

    /// Whether a select screen is up: HAND_SELECT, GRID_SELECT (or the deck grid, DECK_SELECT),
    /// or the card reward screen (CARD_CHOICE in combat, CARD_REWARD out of it).
    fn select_screen_up(&self) -> bool {
        let g = self.g;
        g.ui.is_screen_up
            && matches!(
                g.ui.screen,
                CurrentScreen::HandSelect | CurrentScreen::Grid | CurrentScreen::CardReward
            )
    }

    /// The card reward screen's cards (CARD_CHOICE in combat, CARD_REWARD out of it: the screen's
    /// `rewardGroup`, in screen order, which is public: the screen lays them out left to right);
    /// none at any other decision. They are held by no pile.
    pub fn choices(&self) -> impl ExactSizeIterator<Item = CardPublic> + 'a {
        let g = self.g;
        let cards: &[CardRef] =
            if self.select_screen_up() && g.ui.screen == CurrentScreen::CardReward {
                &g.ui.card_reward.reward_group
            } else {
                &[]
            };
        cards.iter().map(move |&c| CardPublic::of(&g.cards[c]))
    }

    /// The reward item whose cards the card reward screen shows (CARD_REWARD: `rItem`'s index in
    /// the reward screen's list, `OFFER_REWARD` rows' `group`); `None` in combat (CARD_CHOICE) or
    /// with no card reward screen up.
    pub fn reward_item(&self) -> Option<usize> {
        let g = self.g;
        if self.in_combat() || !self.select_screen_up() || g.ui.screen != CurrentScreen::CardReward
        {
            return None;
        }
        g.ui.card_reward.r_item
    }

    /// Calls `f(card, item)` for every card of every CARD item of the reward screen while it is
    /// up (COMBAT_REWARD), with the item's index in the screen's list: public by decision (DESIGN
    /// §7.4: the cards are generated at reward creation and the player can look at them for
    /// free). Nothing at any other decision.
    pub fn for_each_reward_card(&self, mut f: impl FnMut(CardPublic, usize)) {
        let g = self.g;
        if !g.ui.is_screen_up || g.ui.screen != CurrentScreen::CombatReward {
            return;
        }
        for (k, it) in g.ui.combat_reward.rewards.iter().enumerate() {
            if it.ty == RewardType::Card {
                for &c in &it.cards {
                    f(CardPublic::of(&g.cards[c]), k);
                }
            }
        }
    }

    /// The action whose select screen is up (the current action) with its [`select_class`]
    /// entry. `None` when the class is not named there: debug builds then panic unless the
    /// combat is over (lockstep campaigns and the env tests run with debug assertions), so a new
    /// select class cannot reach the observation unclassified; release builds show it with
    /// purpose NONE and no held cards.
    fn select_opener(&self) -> Option<(SelectPurpose, bool, &'a Action)> {
        let g = self.g;
        let a = g.am.current.as_ref();
        let named = a.and_then(|a| select_class(a).map(|(p, held)| (p, held, a)));
        debug_assert!(
            named.is_some() || g.outcome.is_some() || g.player.c.is_dead,
            "a select screen opened by an action class the env does not name ({:?}): add it to \
             sts_env::sts::view::select_class",
            a.map(Action::class)
        );
        named
    }

    /// The source of a select a power's hook opened (schema 2.0): the power, which the player
    /// holds while its select is up (its hook queued the action in the same chain of actions:
    /// the turn's end for Retain Cards, the turn's start for Tools of the Trade and Foresight).
    /// The env names a power only when the player holds it: otherwise debug builds panic (as
    /// [`Self::select_opener`] does for an unnamed class) and a release build shows NONE.
    fn power_source(&self, id: PowerId) -> SelectSource {
        let held = has_power(self.g, Creature::Player, id);
        debug_assert!(
            held || self.g.outcome.is_some() || self.g.player.c.is_dead,
            "a select named as {id:?}'s, which the player does not hold: check \
             sts_env::sts::view::select_origin against the action's creators"
        );
        if held {
            SelectSource::Power(id)
        } else {
            SelectSource::None
        }
    }

    /// Who opened the select screen and what for, from the action that opened it
    /// ([`select_class`]) and the card being played.
    ///
    /// **A select a power's hook opened names the power** (schema 2.0, `select_source_kind`
    /// POWER; a rule, with the jar's three cases, found by a grep of every class under
    /// `powers/` for the select screens and the actions that open them): Retain Cards queues
    /// `RetainCardsAction` at the turn's end (J:powers/RetainCardPower.java:33-41; its one
    /// creator); Tools of the Trade queues a `DiscardAction` at the turn's start, after the draw
    /// (J:powers/ToolsOfTheTradePower.java:35-39; the one `DiscardAction` that opens a hand
    /// select with no card in use: the others are queued by a card's `use`, or discard the whole
    /// hand, or at random); Foresight queues a `ScryAction` at the turn's start
    /// (J:powers/watcher/ForesightPower.java:29-37). A scry with no card of its own is
    /// Foresight's or the relic Melange's (J:relics/Melange.java:20-24, at a shuffle), so the
    /// engine's action carries its opener (`ScryOpener`, not Java), and that goes before the
    /// card in use (a shuffle comes from a draw, so a card could be in use when Melange's grid
    /// opens; in the env's tests the drawing card's `UseCardAction` always ran first: Melange
    /// queues its scry at the bottom). No other power opens a
    /// select: a power that makes or replays a card leaves the select to that card's action,
    /// whose source is the card.
    fn select_origin(&self) -> (SelectSource, SelectPurpose) {
        let g = self.g;
        let card = match g.player.card_in_use {
            Some(c) => SelectSource::Card(g.cards[c].id),
            None => SelectSource::None,
        };
        match self.select_opener() {
            Some((purpose, _, Action::RetainCards(_))) => {
                (self.power_source(PowerId::RetainCards), purpose)
            }
            Some((purpose, _, Action::Discard(_))) if card == SelectSource::None => {
                (self.power_source(PowerId::ToolsOfTheTrade), purpose)
            }
            Some((purpose, _, Action::Scry(a))) => {
                let src = match a.opener {
                    ScryOpener::Card => card,
                    ScryOpener::Foresight => self.power_source(PowerId::WireheadingPower),
                    ScryOpener::Melange => SelectSource::Relic(RelicId::Melange),
                };
                (src, purpose)
            }
            // The Stance Potion's choice of Wrath or Calm (J:potions/StancePotion.java:33-39;
            // schema 2.0, NONE until 1.26): the potion's own action, as Elixir's below. Wish's
            // `ChooseOneAction` has its card in use.
            Some((purpose, _, Action::ChooseOne(_))) if card == SelectSource::None => {
                (SelectSource::Potion(PotionId::StancePotion), purpose)
            }
            // Toolbox's choice of one of three colorless cards at the fight's start
            // (J:relics/Toolbox.java:20-23, the only creator of ChooseOneColorless in the jar):
            // the relic's action, opened with no card in use. Schema 2.0 (the training
            // session's call, 2026-11-23: "the right moment for a breaking change"); until 1.26 it
            // showed NONE, an Ironclad's too.
            Some((purpose, _, Action::ChooseOneColorless(_))) => {
                (SelectSource::Relic(RelicId::Toolbox), purpose)
            }
            // Discard any number, then draw as many (J:actions/unique/GamblingChipAction.java):
            // the relic's action, or Gambler's Brew's with `notChip`.
            Some((purpose, _, Action::GamblingChip(a))) => {
                let src = if a.notchip {
                    SelectSource::Potion(PotionId::GamblersBrew)
                } else {
                    SelectSource::Relic(RelicId::GamblingChip)
                };
                (src, purpose)
            }
            // A potion's own select: the potion is used at a COMBAT_TURN decision, where no card
            // is in use (potion use is not offered at a select, DESIGN §7.2), and its action
            // opens the screen before any card is played. A card that queues the same class is
            // in use until its UseCardAction, which follows its own actions (True Grit, Burning
            // Pact). Elixir: exhaust any number (J:potions/Elixir.java:34-38); Liquid Memories:
            // discard pile to hand (J:potions/LiquidMemories.java:42-44).
            Some((purpose, _, Action::Exhaust(_))) if card == SelectSource::None => {
                (SelectSource::Potion(PotionId::ElixirPotion), purpose)
            }
            Some((purpose, _, Action::BetterDiscardPileToHand(_)))
                if card == SelectSource::None =>
            {
                (SelectSource::Potion(PotionId::LiquidMemories), purpose)
            }
            // The card choices: Nilry's Codex's action at the end of the turn
            // (J:relics/NilrysCodex.java), and DiscoveryAction from the Attack, Skill and Power
            // potions, which name their card type (J:potions/AttackPotion.java and the others);
            // an untyped DiscoveryAction is the Discovery card's (the card in use) or, colorless,
            // the Colorless Potion's.
            Some((purpose, _, Action::Codex(_))) => {
                (SelectSource::Relic(RelicId::NilrysCodex), purpose)
            }
            Some((purpose, _, Action::Discovery(a))) if card == SelectSource::None => {
                let src = match a.card_type {
                    Some(CardType::Attack) => SelectSource::Potion(PotionId::AttackPotion),
                    Some(CardType::Skill) => SelectSource::Potion(PotionId::SkillPotion),
                    Some(CardType::Power) => SelectSource::Potion(PotionId::PowerPotion),
                    _ if a.return_colorless => SelectSource::Potion(PotionId::ColorlessPotion),
                    _ => SelectSource::None,
                };
                (src, purpose)
            }
            Some((purpose, _, _)) => (card, purpose),
            None => (card, SelectPurpose::None),
        }
    }

    /// The hand select's picks, in pick order (only while that screen is up).
    pub fn hand_selected(&self) -> impl ExactSizeIterator<Item = CardPublic> + 'a {
        let g = self.g;
        let picks: &[CardRef] = if g.ui.is_screen_up && g.ui.screen == CurrentScreen::HandSelect {
            &g.ui.hand_select.selected
        } else {
            &[]
        };
        picks.iter().map(move |&c| CardPublic::of(&g.cards[c]))
    }

    /// The open grid select, if any: over a combat pile, over the master deck (DECK_SELECT), or
    /// over new cards to pick from (DECK_SELECT, The Library's; schema 1.14).
    pub fn grid(&self) -> Option<GridView<'a>> {
        let g = self.g;
        if !g.ui.is_screen_up || g.ui.screen != CurrentScreen::Grid {
            return None;
        }
        let cards = match (g.ui.grid.target, &g.ui.grid.deck_target) {
            // A grid over a group that is no pile (Secret Technique, Secret Weapon) shows
            // draw-pile cards: its source is the draw pile.
            // The Scry grid's group is the pile's top cards in pile order (schema 2.0: each row
            // shows its card's position); the others' are sorted copies, shown as a multiset.
            _ if g.ui.grid.group_target => GridCards::Pile {
                pile: Pile::Draw,
                cards: &g.ui.grid.group,
                selected: &g.ui.grid.selected,
                top_first: self.in_combat() && matches!(g.am.current, Some(Action::Scry(_))),
            },
            (Some(pile), _) => GridCards::Pile {
                pile,
                cards: sts_engine::cards::card_group::pile(g, pile),
                selected: &g.ui.grid.selected,
                top_first: false,
            },
            (None, Some(indices)) => GridCards::Deck {
                indices,
                selected: &g.ui.grid.deck_selected,
            },
            // New card objects to pick from (The Library's); the confirmation grid (Calling
            // Bell, Pandora's Box: confirm only) shows none, as before 1.14.
            (None, None) => match &g.ui.grid.arena_target {
                Some(cards) if !g.ui.grid.is_just_for_confirming => GridCards::Offer {
                    cards,
                    selected: &g.ui.grid.selected,
                },
                _ => return None,
            },
        };
        Some(GridView { g, cards })
    }

    /// Calls `f` for every card the select screen's action holds out of every pile while the
    /// screen is up (SET_ASIDE), in the action's own order, for the classes [`select_class`]
    /// marks as holding public cards: Armaments' `cannotUpgrade`, Dual Wield's
    /// `cannotDuplicate`, Exhume's `exhumes`. They left the hand or the exhaust pile in view and
    /// return there when the screen closes. Nothing outside a select screen, and nothing for any
    /// other class (a card an action holds is hidden unless its class is named).
    pub fn for_each_set_aside(&self, mut f: impl FnMut(CardPublic)) {
        let g = self.g;
        // Out of combat no action holds cards (a deck grid's cards stay in the master deck).
        if !self.in_combat()
            || !g.ui.is_screen_up
            || !matches!(g.ui.screen, CurrentScreen::HandSelect | CurrentScreen::Grid)
        {
            return;
        }
        let Some((_, true, a)) = self.select_opener() else {
            return;
        };
        let p = &g.player;
        a.visit_cards(g, &mut |c| {
            let located = p.hand.contains(&c)
                || p.draw.contains(&c)
                || p.discard.contains(&c)
                || p.exhaust.contains(&c)
                || p.limbo.contains(&c)
                || p.card_in_use == Some(c)
                || g.ui.hand_select.selected.contains(&c);
            if !located {
                f(CardPublic::of(&g.cards[c]));
            }
        });
    }

    /// The potion slots, in slot order.
    pub fn potions(&self) -> impl Iterator<Item = PotionPublic> + 'a {
        let g = self.g;
        g.player.potions.iter().map(move |p| match p {
            Some(p) => PotionPublic {
                id: Some(p.id),
                potency: sts_engine::potions::get_potency(g, p.id),
            },
            None => PotionPublic {
                id: None,
                potency: 0,
            },
        })
    }
}
