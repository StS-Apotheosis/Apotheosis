//! Java: (the oracle's `scenario` command; docs/contracts/protocol.md §4.5, DESIGN §7.8) —
//! `CombatSpec` and the SetupOp script that both engines run identically.

use std::fmt;

use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::content::ContentMask;
use crate::dungeons::abstract_dungeon;
use crate::game::{Game, LevelChances, Stop};
use crate::generated::enums::PlayerClass;
use crate::generated::ids::{CardId, EncounterId, PotionId, RelicId};
use crate::generated::lists::ACTS;
use crate::helpers::{card_library, monster_helper, seed_helper};
use crate::potions;
use crate::relics::{self, Relic};
use crate::rng::{Stream, StsRandom};
use crate::rooms::{Room, RoomClass};
use crate::trace::TraceOpts;

/// One master-deck entry: `CardLibrary.getCopy(id, upgrades, misc)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeckEntry {
    pub id: CardId,
    pub upgrades: i32,
    pub misc: i32,
}

/// One relic entry, in acquisition order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelicEntry {
    pub id: RelicId,
    pub counter: Option<i32>,
    pub used_up: Option<bool>,
    pub grayscale: Option<bool>,
    /// `card` (protocol.md §4.5; 2026-10-06, the Act-2 exam): the master-deck index of the card a bottled
    /// relic holds (Bottled Flame, Lightning or Tornado only, [`BOTTLED_RELICS`]), set the way the
    /// save loader restores one (J:core/CardCrawlGame.java:992-1043): the deck card's
    /// `inBottleFlame`/`inBottleLightning`/`inBottleTornado` set and the relic's `card` field the
    /// deck card itself. `None`: no card bottled (the relic as `instantObtain` leaves it).
    pub card: Option<i32>,
}

/// The relics a spec's relic entry may name a bottled card for ([`RelicEntry::card`]), each with
/// the type of card its `onEquip` grid offers (J:relics/BottledFlame.java:30-51, attacks;
/// BottledLightning, skills; BottledTornado, powers). The type is the game's, not a rule of the
/// spec: the save loader bottles whatever card the save names.
pub const BOTTLED_RELICS: [(RelicId, crate::generated::enums::CardType); 3] = [
    (
        RelicId::BottledFlame,
        crate::generated::enums::CardType::Attack,
    ),
    (
        RelicId::BottledLightning,
        crate::generated::enums::CardType::Skill,
    ),
    (
        RelicId::BottledTornado,
        crate::generated::enums::CardType::Power,
    ),
];

/// The seven run-level streams a spec may set counters for (protocol.md §4.5 `rng_counters`),
/// in `loadSeeds` order.
pub const RUN_LEVEL_STREAMS: [Stream; 7] = [
    Stream::MonsterRng,
    Stream::EventRng,
    Stream::MerchantRng,
    Stream::CardRng,
    Stream::TreasureRng,
    Stream::RelicRng,
    Stream::PotionRng,
];

/// The highest ascension level a spec may name (`AbstractDungeon.ascensionLevel`; the game's
/// character select offers 1..=20, J:screens/charSelect/CharacterOption.java:157-158). A spec's
/// `ascension` is in `0..=MAX_ASCENSION`; both sides refuse anything else as a `bad_request`.
pub const MAX_ASCENSION: i32 = 20;

/// The highest floor a spec may name in any room: the map's 15 rows (protocol.md §4.5). A
/// spec's `floor` is in `1..=MAX_FLOOR`, or [`BOSS_FLOOR`] in a boss room; both sides refuse
/// anything else as a `bad_request`.
pub const MAX_FLOOR: i32 = 15;

/// The floor a boss room may also name: an act's boss is on the floor after the map's last row
/// (Act 1's on floor 16), entered through the boss node `new MapRoomNode(-1, 15)`
/// (J:map/DungeonMap.java:75).
pub const BOSS_FLOOR: i32 = 16;

/// The highest `act` whose specs follow the map's rules under every `stop` (protocol.md §4.5):
/// Acts 1 to 3, 15 map rows and a boss floor each (a `combat_end` fight keeps the run's Exordium,
/// b133; an act start at Act 2 or 3 builds the run's later acts first, M5 track D). The scenario
/// tool's content table names it (`max_act`). Act 4 has rules of its own: its fights under
/// `combat_end` ([`ACT4_FLOORS`]) and an act start at its rest site ([`SpecRoom::Rest`]); both
/// are within [`MAX_COMBAT_ACT`].
pub const MAX_ACT: i32 = 3;

/// The highest `act` a spec may name (protocol.md §4.5): under `combat_end` Act 4's fights
/// (Shield and Spear, the Heart; A4-M) as Acts 2-3's, with `actNum` 4 and the run's Exordium,
/// which no combat reads, on Act 4's real floors ([`ACT4_FLOORS`]); as an act start (HL-ENG,
/// 2026-10-07) TheEnding's rest site only ([`SpecRoom::Rest`], [`ACT4_REST_FLOORS`]), under the
/// final act with the three keys ([`CombatSpec::final_act`]).
pub const MAX_COMBAT_ACT: i32 = 4;

/// The floors an Act-4 act start may name (protocol.md §4.5; HL-ENG): TheEnding's rest site is
/// its first room, the Act-3 VictoryRoom's floor + 1: 52 after the Act-3 boss on floor 50, 53 at
/// A20 after the second boss on 51 (the writers' rule; a Secret Portal's lower floors are not
/// named). Either is accepted at any level.
pub const ACT4_REST_FLOORS: std::ops::RangeInclusive<i32> = 52..=53;

/// TheEnding's rest site, the node an Act-4 act start enters (`generateSpecialMap`'s `(3, 0)`,
/// J:dungeons/TheEnding.java:65-134; `dungeons::the_ending::generate_special_map`).
pub const ACT4_REST_NODE: (i32, i32) = (3, 0);

/// The value of [`CombatSpec::encounter`] in a rest spec ([`SpecRoom::Rest`]), which has no fight:
/// the protocol's `encounter` is absent there (`from_json` refuses one, `to_json` writes none) and
/// `validate` requires this placeholder, so two rest specs that differ only in it cannot exist.
/// Nothing reads it: step 5 forces no encounter for a rest site, and the content mask and the
/// env skip it. (TheEnding's elite, the act's own key: any id would do.)
pub const NO_ENCOUNTER: EncounterId = EncounterId::ShieldAndSpear;

/// `final_act` (protocol.md §4.5; HL-ENG, 2026-10-07): a spec of a run with the final act on
/// (`Settings.isFinalActAvailable`), holding these keys at its start (`Settings.hasRubyKey`,
/// `hasEmeraldKey`, `hasSapphireKey`). An act start sets the flag and the keys where a run's
/// final act is set, the `CHAR_SELECT` point before Exordium's constructor (`dungeons::
/// new_run_final_act`; the oracle's `Runs.embark`), so every act the start builds sees them: an
/// act built with the emerald held marks no burning elite (`setEmeraldElite` draws nothing). A
/// row holding the emerald thus plays its act without one (its own was behind it, or in an
/// earlier act); a row without it meets the act's burning elite wherever the seed's map puts it.
/// The game's save reload does the same: `loadPlayerSave` restores the keys before the act's
/// save constructor regenerates its map (J:core/CardCrawlGame.java:870-877,
/// J:dungeons/TheCity.java:45-61), so a start is the row's run reloaded at its floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FinalActKeys {
    pub ruby: bool,
    pub emerald: bool,
    pub sapphire: bool,
}

impl FinalActKeys {
    /// The three keys held: the only keys an Act-4 start may name.
    pub const ALL: FinalActKeys = FinalActKeys {
        ruby: true,
        emerald: true,
        sapphire: true,
    };

    /// The game's statics these keys give: the final act available, and the keys.
    pub const fn to_final_act(self) -> crate::game::FinalAct {
        crate::game::FinalAct {
            available: true,
            ruby: self.ruby,
            emerald: self.emerald,
            sapphire: self.sapphire,
        }
    }

    /// Whether all three are held.
    pub const fn all(self) -> bool {
        self.ruby && self.emerald && self.sapphire
    }
}

/// The floors an Act-4 spec may name (protocol.md §4.5; the A4-K review's decision, logged for the
/// user): TheEnding's rooms are the Act-3 VictoryRoom's floor + 1 to + 4 (A0: the rest site 52,
/// the shop 53, Shield and Spear 54, the Heart 55, the TrueVictoryRoom 56; one higher at A20,
/// after the second Act-3 boss), so 52..=57 in any room. A Secret Portal in Act 3 lowers them;
/// no spec names those floors. Not [`first_floor`]'s rule of 15 rows and a boss floor: TheEnding's
/// map has five rows and its boss is entered from row 2 (J:map/DungeonMap.java:61).
pub const ACT4_FLOORS: std::ops::RangeInclusive<i32> = 52..=57;

/// The floors one act spans: its 15 map rows, its boss floor and its boss chest's floor (Act 1:
/// floors 1-15, the boss on 16, the boss chest on 17; Act 2's first row is floor 18, Act 3's 35).
pub const FLOORS_PER_ACT: i32 = 17;

/// The first map row's floor of `act`: 1 for Act 1, 18 for Act 2, 35 for Act 3 (the map click
/// after the boss chest's floor increments `floorNum` into the new act's row 0,
/// J:dungeons/AbstractDungeon.java:1855).
pub const fn first_floor(act: i32) -> i32 {
    (act - 1) * FLOORS_PER_ACT + 1
}

/// The boss floor of `act`: [`BOSS_FLOOR`] (16) for Act 1, 33 for Act 2, 50 for Act 3.
pub const fn boss_floor(act: i32) -> i32 {
    first_floor(act) + MAX_FLOOR
}

/// The map row `y` of `floor` in `act` (`floor - first_floor(act)`): step 6's inert node of a
/// combat scenario is `(0, y)`.
pub const fn map_row(act: i32, floor: i32) -> i32 {
    floor - first_floor(act)
}

/// The map's boss node, `new MapRoomNode(-1, 15)` (J:map/DungeonMap.java:75): a boss spec's
/// `currMapNode` after step 6, and what the boss click pushes onto an empty path, `(1, 15)`
/// (J:map/DungeonMap.java:81-83). The map module owns them; a node of a CombatSpec (`node`,
/// protocol.md §4.5) has `0 <= x < MAP_WIDTH` and `y = floor - 1 < MAP_HEIGHT`.
pub use crate::map::{BOSS_NODE, BOSS_PATH_ENTRY, MAP_HEIGHT, MAP_WIDTH};

/// The largest `max_hp` the engine accepts. Java's int arithmetic wraps where Rust's
/// overflow-checked builds panic (e.g. Burning Blood's heal near `i32::MAX`); no real run comes
/// near this bound, so larger values are `unsupported` rather than modelled.
pub const MAX_HP_SUPPORTED: i32 = 999_999;

/// The spec's `room` (protocol.md §4.5): the room class step 6 enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecRoom {
    /// `"monster"`: `new MonsterRoom()`, the encounter at the head of `monsterList`.
    Monster,
    /// `"elite"`: `new MonsterRoomElite()` (`eliteTrigger`), the head of `eliteMonsterList`.
    Elite,
    /// `"boss"`: `new MonsterRoomBoss()`, `bossKey` (with the head of `bossList`).
    Boss,
    /// `"rest"` (HL-ENG, 2026-10-07): TheEnding's rest site, the first room of Act 4
    /// ([`ACT4_REST_NODE`]), entered by an Act-4 act start; no fight, so no encounter
    /// ([`NO_ENCOUNTER`]). Any other spec naming it is a `bad_request`.
    Rest,
}

impl SpecRoom {
    /// The protocol's name.
    pub const fn name(self) -> &'static str {
        match self {
            SpecRoom::Monster => "monster",
            SpecRoom::Elite => "elite",
            SpecRoom::Boss => "boss",
            SpecRoom::Rest => "rest",
        }
    }

    pub fn from_name(s: &str) -> Option<SpecRoom> {
        match s {
            "monster" => Some(SpecRoom::Monster),
            "elite" => Some(SpecRoom::Elite),
            "boss" => Some(SpecRoom::Boss),
            "rest" => Some(SpecRoom::Rest),
            _ => None,
        }
    }

    /// Whether the room holds the spec's fight (every room but [`SpecRoom::Rest`]).
    pub const fn has_fight(self) -> bool {
        !matches!(self, SpecRoom::Rest)
    }

    /// The room a run meets `e` in, from the acts' generated lists: `Boss` for a key of a boss
    /// list (`initializeBoss`), `Elite` for a key of an elite list (`generateElites`' pool, or
    /// TheEnding's fixed list), `Monster` for the rest: the hallway pools, and the event
    /// encounters, which go in a plain monster room here although a run meets them in an event
    /// room whose event may set `eliteTrigger = true` ("Lagavulin Event" from Dead Adventurer,
    /// "Colosseum Nobs" from the Colosseum: J:events/exordium/DeadAdventurer.java:113,
    /// events/city/Colosseum.java:63). M3's event rooms will need `elite_trigger` in the spec
    /// and in the canonical room record. For spec generators (lockstep campaigns, the env's
    /// `fill_spec`); a spec itself may put any encounter in any room, as
    /// `MonsterHelper.getEncounter` does.
    pub fn of_encounter(e: EncounterId) -> SpecRoom {
        if ACTS.iter().any(|a| a.bosses_unshuffled.contains(&e)) {
            SpecRoom::Boss
        } else if ACTS.iter().any(|a| {
            a.fixed_elite_list.contains(&e)
                || a.monster_list_calls
                    .iter()
                    .any(|c| c.elites && c.raw.iter().any(|w| w.encounter == e))
        }) {
            SpecRoom::Elite
        } else {
            SpecRoom::Monster
        }
    }

    /// The new room object of step 6.
    pub fn new_room(self) -> Room {
        match self {
            SpecRoom::Monster => Room::monster_room(),
            SpecRoom::Elite => Room::monster_room_elite(),
            SpecRoom::Boss => Room::monster_room_boss(),
            SpecRoom::Rest => Room::rest_room(),
        }
    }
}

/// `CombatSpec` (protocol.md §4.5). `stop` (default `combat_end`) says where the episode ends;
/// with `act_end` the combat is the first room of an act played to its end (M3 plan, the node
/// rule of notes/archive/m3.review.md item 1), entered at the map node `node`; with `none` (M5) the run
/// plays on through the act transitions to `VICTORY` or `DEATH`. Both are act starts
/// ([`CombatSpec::act_start`]).
#[derive(Debug, PartialEq, Eq)]
pub struct CombatSpec {
    pub seed: i64,
    pub act: i32,
    pub floor: i32,
    pub room: SpecRoom,
    pub encounter: EncounterId,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    pub energy_master: i32,
    pub master_hand_size: i32,
    pub deck: Vec<DeckEntry>,
    pub relics: Vec<RelicEntry>,
    pub potion_slots: i32,
    pub potions: Vec<Option<PotionId>>,
    /// Counters of [`RUN_LEVEL_STREAMS`], in that order.
    pub rng_counters: [i32; 7],
    pub card_blizz_randomizer: i32,
    pub blizzard_potion_mod: i32,
    /// `AbstractDungeon.ascensionLevel` (with `isAscensionMode` = level > 0), set before step 6
    /// builds the encounter's monsters: their HP, damage and move branches read it. Optional in
    /// every serialised form, default 0 (protocol.md §4.5). The run-start effects of a level
    /// (Ascender's Bane, the potion slot, the max HP; J:dungeons/AbstractDungeon.java:2715-2725,
    /// characters/AbstractPlayer.java:188-190) are not applied: the spec's deck, slots and HP
    /// already say what the player has. An act start (`stop` `act_end` or `none`) builds its run
    /// at this level too (the map's elite count), the effects overwritten by steps 2 and 4.
    pub ascension: i32,
    /// `stop` (protocol.md §4.5): `combat_end` (the default, the only v1 value), `act_end` (M3:
    /// play the act from this combat to its end), or `none` (M5: play the run to its end).
    pub stop: Stop,
    /// `node` (protocol.md §4.5, with an act start): the map node `(x, y)` step 6 enters,
    /// `AbstractDungeon.map.get(y).get(x)` on the act's own map, whose room must be the spec's
    /// `room` (`MonsterRoom` for `"monster"`, `MonsterRoomElite` for `"elite"`) and whose `y` is
    /// the floor's row ([`map_row`]: `floor - 1`, `- 18`, `- 35`). Absent for a boss spec (the
    /// map's boss node, [`BOSS_NODE`]) and under `combat_end` (step 6's inert node, protocol.md
    /// §4.5).
    pub node: Option<(i32, i32)>,
    /// `survival` (protocol.md §4.5; M5, test-only): a survival episode. SetupOp step 4 sets the
    /// player's max HP and HP to [`crate::game::SURVIVAL_HP`] in place of `max_hp` and `hp`, and
    /// the test-only input `auto_win` is legal at every COMBAT_TURN decision
    /// ([`crate::game::EngineConfig::survival`]). Written only when true.
    pub survival: bool,
    /// `final_act` (protocol.md §4.5; HL-ENG, 2026-10-07; an act start only): the run's final
    /// act on, with these keys held at the start ([`FinalActKeys`]); `None` (written only when
    /// set) is the final act off, every spec before the field. An Act-4 start needs all three.
    pub final_act: Option<FinalActKeys>,
    /// `character` (protocol.md §4.5; the multi-character port's step S4): the class the run is
    /// embarked as (`CardCrawlGame.chosenCharacter`), which the SetupOp does not overwrite: the
    /// run's card pools, relic tier lists and potion pool are the class's, and so is whatever
    /// else Java reads from `player.chosenClass` or the class's object (the A14 max-HP loss of an
    /// act start's run, Match and Keep's card, Note For Yourself's pref; from step S5 the orb
    /// slots). The deck, relics, HP, gold and energy stay the spec's: a spec may give any class
    /// any card. **Absent means the Ironclad**, and the key is written only for another class,
    /// so every spec before the field keeps its bytes and its meaning.
    pub character: PlayerClass,
}

crate::clone_fields!(CombatSpec {
    seed,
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
    stop,
    node,
    survival,
    final_act,
    character,
});

/// A spec the engine refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecError {
    /// Malformed (the oracle's `bad_request`).
    BadRequest(String),
    /// Valid but not implemented (the oracle's `unsupported`, or content not ported yet).
    Unsupported(String),
    /// The seed spells a trial name (the oracle's `refused_seed`; protocol.md §4.4-4.5).
    RefusedSeed(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpecError::BadRequest(m) => write!(f, "bad_request: {m}"),
            SpecError::Unsupported(m) => write!(f, "unsupported: {m}"),
            SpecError::RefusedSeed(m) => write!(f, "refused_seed: {m}"),
        }
    }
}

impl std::error::Error for SpecError {}

impl CombatSpec {
    /// The Ironclad starting loadout (5 Strike_R, 4 Defend_R, Bash; Burning Blood; 80/80 HP,
    /// 99 gold, 3 empty potion slots) against `encounter` in a monster room on Act 1 floor 1.
    pub fn ironclad_starter(seed: i64, encounter: EncounterId) -> CombatSpec {
        let mut deck = Vec::new();
        for _ in 0..5 {
            deck.push(DeckEntry {
                id: CardId::StrikeR,
                upgrades: 0,
                misc: 0,
            });
        }
        for _ in 0..4 {
            deck.push(DeckEntry {
                id: CardId::DefendR,
                upgrades: 0,
                misc: 0,
            });
        }
        deck.push(DeckEntry {
            id: CardId::Bash,
            upgrades: 0,
            misc: 0,
        });
        CombatSpec {
            seed,
            act: 1,
            floor: 1,
            room: SpecRoom::Monster,
            encounter,
            hp: 80,
            max_hp: 80,
            gold: 99,
            energy_master: 3,
            master_hand_size: 5,
            deck,
            relics: vec![RelicEntry {
                id: RelicId::BurningBlood,
                counter: None,
                used_up: None,
                grayscale: None,
                card: None,
            }],
            potion_slots: 3,
            potions: vec![None; 3],
            rng_counters: [0; 7],
            card_blizz_randomizer: 5,
            blizzard_potion_mod: 0,
            ascension: 0,
            stop: Stop::CombatEnd,
            node: None,
            survival: false,
            final_act: None,
            character: PlayerClass::Ironclad,
        }
    }

    /// Whether the spec starts an act at a map node (`stop` `act_end` or `none`): its run is
    /// built at the spec's level under the mask, through the spec's act (protocol.md §4.5).
    pub fn act_start(&self) -> bool {
        self.stop != Stop::CombatEnd
    }

    /// Whether the spec names a nonzero `rng_counters` value (protocol.md §4.5 step 0): with
    /// `act_end` the run-level streams are then normalised as for a combat scenario instead of
    /// keeping the constructor's state. An absent object and explicit zeros are the same bytes
    /// to both sides (`CombatSpec::to_json` writes the seven keys always), so the rule is on the
    /// values.
    pub fn names_rng_counters(&self) -> bool {
        self.rng_counters.iter().any(|&c| c != 0)
    }

    /// Checks the protocol's rules and the engine's content coverage, refusing exactly what the
    /// oracle refuses (java/oracle/src/sts/oracle/Scenario.java) plus content not ported yet.
    pub fn validate(&self) -> Result<(), SpecError> {
        let bad = |m: String| Err(SpecError::BadRequest(m));
        let unsupported = |m: String| Err(SpecError::Unsupported(m));
        if let Some(name) = seed_helper::trial_name(self.seed) {
            return Err(SpecError::RefusedSeed(format!(
                "seed {} spells the trial name {name}",
                self.seed
            )));
        }
        // `act` (protocol.md §4.5): 1 to 4 under every stop: an act start at Act 2 or 3 builds
        // the run's later acts first (`dungeons::build_acts_through`; M5 track D), Act 4 is a
        // fight under `combat_end` (A4-M) or TheEnding's rest site under an act start (HL-ENG).
        if !(1..=MAX_COMBAT_ACT).contains(&self.act) {
            return unsupported(format!(
                "act {} (1 to {MAX_COMBAT_ACT} under stop \"{}\")",
                self.act,
                self.stop.protocol_name()
            ));
        }
        // The rest site (HL-ENG): Act 4's act start and nothing else, before the floor rules,
        // which depend on it.
        if self.room == SpecRoom::Rest {
            if self.act != 4 {
                return bad("room \"rest\" is TheEnding's rest site (act 4 only)".to_string());
            }
            if !self.act_start() {
                return bad(
                    "room \"rest\" needs stop \"act_end\" or \"none\" (an act start: a rest site \
                     has no fight)"
                        .to_string(),
                );
            }
        } else if self.act == 4 && self.act_start() {
            return bad(
                "an act start at act 4 enters TheEnding's rest site (room \"rest\")".to_string(),
            );
        }
        let (first, last, boss) = (
            first_floor(self.act),
            first_floor(self.act) + MAX_FLOOR - 1,
            boss_floor(self.act),
        );
        if self.room == SpecRoom::Rest {
            if !ACT4_REST_FLOORS.contains(&self.floor) {
                return bad(format!(
                    "floor {} not in {}..={} for TheEnding's rest site",
                    self.floor,
                    ACT4_REST_FLOORS.start(),
                    ACT4_REST_FLOORS.end()
                ));
            }
        } else if self.act == 4 {
            if !ACT4_FLOORS.contains(&self.floor) {
                return bad(format!(
                    "floor {} not in {}..={} in act 4 (TheEnding's floors)",
                    self.floor,
                    ACT4_FLOORS.start(),
                    ACT4_FLOORS.end()
                ));
            }
        } else if !((first..=last).contains(&self.floor)
            || (self.floor == boss && self.room == SpecRoom::Boss))
        {
            return bad(format!(
                "floor {} not in {first}..={last} in act {} ({boss} only in a boss room)",
                self.floor, self.act
            ));
        }
        // `stop` and `node` (protocol.md §4.5): a node comes only with an act start (`act_end`,
        // or `none`, M5), where a hallway or elite spec needs one on the floor's row of its act's
        // map and a boss spec none (the map's boss node).
        match (self.stop, self.room, self.node) {
            (Stop::CombatEnd, _, Some(_)) => {
                return bad("node needs stop \"act_end\" or \"none\"".to_string());
            }
            (Stop::CombatEnd, _, None) => {}
            (_, SpecRoom::Boss, Some(_)) => {
                return bad("a boss spec takes no node (the map's boss node is used)".to_string());
            }
            (_, SpecRoom::Rest, Some(_)) => {
                return bad(
                    "a rest spec takes no node (TheEnding's rest site (3, 0) is used)".to_string(),
                );
            }
            (_, SpecRoom::Rest, None) => {}
            (stop, SpecRoom::Monster | SpecRoom::Elite, None) => {
                return bad(format!(
                    "stop \"{}\" needs node {{x, y}} for a monster or elite room",
                    stop.protocol_name()
                ));
            }
            (_, _, Some((x, y))) => {
                if !(0..MAP_WIDTH).contains(&x) {
                    return bad(format!("node x {x} not in 0..{MAP_WIDTH}"));
                }
                let (first, row) = (first_floor(self.act), map_row(self.act, self.floor));
                if y != row {
                    return bad(format!("node y {y} must be floor - {first} ({row})"));
                }
            }
            (_, SpecRoom::Boss, None) => {}
        }
        // `final_act` (protocol.md §4.5; HL-ENG): an act start's (a combat scenario's run is the
        // seed's Exordium, built for no act), and an Act-4 start's with the three keys (the door
        // opens only with them).
        match self.final_act {
            Some(_) if !self.act_start() => {
                return bad("final_act needs stop \"act_end\" or \"none\" (an act start)".into());
            }
            Some(k) if self.act == 4 && !k.all() => {
                return bad("an act start at act 4 needs final_act with the three keys".into());
            }
            None if self.act == 4 && self.act_start() => {
                return bad("an act start at act 4 needs final_act with the three keys".into());
            }
            _ => {}
        }
        if !(0..=MAX_ASCENSION).contains(&self.ascension) {
            return bad(format!(
                "ascension {} not in 0..={MAX_ASCENSION}",
                self.ascension
            ));
        }
        if !(1 <= self.hp && self.hp <= self.max_hp) {
            return bad(format!("hp {} / max_hp {}", self.hp, self.max_hp));
        }
        if self.max_hp > MAX_HP_SUPPORTED {
            return unsupported(format!(
                "max_hp {} above {MAX_HP_SUPPORTED} (int overflow is not modelled)",
                self.max_hp
            ));
        }
        if self.gold < 0
            || self.potion_slots < 0
            || self.energy_master < 0
            || self.master_hand_size < 0
        {
            return bad(
                "gold, potion_slots, energy_master and master_hand_size must be >= 0".into(),
            );
        }
        if self.rng_counters.iter().any(|&c| c < 0) {
            return bad("rng counters must be >= 0".into());
        }
        if self.potions.len() != self.potion_slots as usize {
            return bad("potions must have exactly potion_slots entries".into());
        }
        if self.room == SpecRoom::Rest {
            // No fight: the protocol's `encounter` is absent (`from_json`), the field the
            // placeholder.
            if self.encounter != NO_ENCOUNTER {
                return bad("a rest spec holds no encounter".to_string());
            }
        } else if !monster_helper::is_implemented(self.encounter) {
            return unsupported(format!(
                "encounter {:?} not ported",
                self.encounter.java_id()
            ));
        }
        for d in &self.deck {
            if !abstract_card::is_implemented(d.id) {
                return unsupported(format!("card {:?} not ported", d.id.java_id()));
            }
            if d.upgrades < 0 {
                return bad("negative upgrades".into());
            }
        }
        for r in &self.relics {
            // `RelicLibrary.isARelic(id)` (the oracle's `Scenario`): Red Circlet is in no library
            // map (`RelicLibrary.getRelic` makes a Circlet of it, as of any unknown key), so no
            // game object of it exists and a spec cannot name it. Circlet, the other fallback, is
            // exempted on both sides (the oracle builds it for its id).
            if r.id == RelicId::RedCirclet {
                return bad(format!("unknown relic id {:?}", r.id.java_id()));
            }
            if !relics::is_implemented(r.id) {
                return unsupported(format!("relic {:?} not ported", r.id.java_id()));
            }
        }
        // `card` (protocol.md §4.5): a bottled relic's deck index, at most one bottle per card
        // (the game's grids leave a bottled card out of every other bottle's choice).
        for (i, r) in self.relics.iter().enumerate() {
            let Some(k) = r.card else { continue };
            if !BOTTLED_RELICS.iter().any(|&(b, _)| b == r.id) {
                return bad(format!(
                    "relic {:?} holds no card (card is for Bottled Flame, Lightning and Tornado)",
                    r.id.java_id()
                ));
            }
            if !(0..self.deck.len() as i64).contains(&(k as i64)) {
                return bad(format!(
                    "relic {:?}: card {k} not a deck index (0..{})",
                    r.id.java_id(),
                    self.deck.len()
                ));
            }
            if self.relics[..i].iter().any(|o| o.card == Some(k)) {
                return bad(format!(
                    "relic {:?}: card {k} is already in another bottle",
                    r.id.java_id()
                ));
            }
        }
        for p in self.potions.iter().flatten() {
            if !potions::is_implemented(*p) {
                return unsupported(format!("potion {:?} not ported", p.java_id()));
            }
        }
        Ok(())
    }

    /// The protocol's `spec` object (protocol.md §4.5).
    pub fn to_json(&self) -> Value {
        let deck = self
            .deck
            .iter()
            .map(|d| {
                let mut p = vec![("id", Value::str(d.id.java_id()))];
                if d.upgrades != 0 {
                    p.push(("upgrades", Value::Int(d.upgrades as i64)));
                }
                if d.misc != 0 {
                    p.push(("misc", Value::Int(d.misc as i64)));
                }
                Value::obj(p)
            })
            .collect();
        let relics = self
            .relics
            .iter()
            .map(|r| {
                let mut p = vec![("id", Value::str(r.id.java_id()))];
                if let Some(c) = r.counter {
                    p.push(("counter", Value::Int(c as i64)));
                }
                if let Some(u) = r.used_up {
                    p.push(("used_up", Value::Bool(u)));
                }
                if let Some(gs) = r.grayscale {
                    p.push(("grayscale", Value::Bool(gs)));
                }
                if let Some(k) = r.card {
                    p.push(("card", Value::Int(k as i64)));
                }
                Value::obj(p)
            })
            .collect();
        let potions = self
            .potions
            .iter()
            .map(|p| Value::opt(*p, |p| Value::obj([("id", Value::str(p.java_id()))])))
            .collect();
        let counters = Value::obj(
            RUN_LEVEL_STREAMS
                .iter()
                .zip(self.rng_counters)
                .map(|(s, c)| (s.java_name(), Value::Int(c as i64))),
        );
        let mut fields = vec![
            ("seed", Value::Int(self.seed)),
            ("act", Value::Int(self.act as i64)),
            ("floor", Value::Int(self.floor as i64)),
            ("room", Value::str(self.room.name())),
        ];
        // A rest site holds no fight: no `encounter` (protocol.md §4.5; HL-ENG).
        if self.room.has_fight() {
            fields.push(("encounter", Value::str(self.encounter.java_id())));
        }
        fields.extend([
            ("hp", Value::Int(self.hp as i64)),
            ("max_hp", Value::Int(self.max_hp as i64)),
            ("gold", Value::Int(self.gold as i64)),
            ("energy_master", Value::Int(self.energy_master as i64)),
            ("master_hand_size", Value::Int(self.master_hand_size as i64)),
            ("deck", Value::Arr(deck)),
            ("relics", Value::Arr(relics)),
            ("potion_slots", Value::Int(self.potion_slots as i64)),
            ("potions", Value::Arr(potions)),
            ("rng_counters", counters),
            (
                "card_blizz_randomizer",
                Value::Int(self.card_blizz_randomizer as i64),
            ),
            (
                "blizzard_potion_mod",
                Value::Int(self.blizzard_potion_mod as i64),
            ),
            ("stop", Value::str(self.stop.protocol_name())),
        ]);
        // Written only when nonzero, so every A0 spec (every spec before ascension existed) is
        // the same bytes as before.
        if self.ascension != 0 {
            fields.push(("ascension", Value::Int(self.ascension as i64)));
        }
        if let Some((x, y)) = self.node {
            fields.push((
                "node",
                Value::obj([("x", Value::Int(x as i64)), ("y", Value::Int(y as i64))]),
            ));
        }
        // Written only when set (test-only), so every other spec is the same bytes as before.
        if self.survival {
            fields.push(("survival", Value::Bool(true)));
        }
        // Written only when set (HL-ENG), so every spec with the final act off is the same bytes
        // as before the field.
        if let Some(k) = self.final_act {
            fields.push((
                "final_act",
                Value::obj([
                    ("emerald", Value::Bool(k.emerald)),
                    ("ruby", Value::Bool(k.ruby)),
                    ("sapphire", Value::Bool(k.sapphire)),
                ]),
            ));
        }
        // Written only for another class than the Ironclad (absent means the Ironclad), so
        // every spec before the field is the same bytes as before.
        if self.character != PlayerClass::Ironclad {
            fields.push(("character", Value::str(self.character.java_name())));
        }
        Value::obj(fields)
    }

    /// Parses the protocol's `spec` object. Unknown fields are refused (protocol.md §2).
    pub fn from_json(v: &Value) -> Result<CombatSpec, SpecError> {
        let bad = |m: &str| SpecError::BadRequest(m.to_string());
        let obj = v.as_object().ok_or_else(|| bad("spec must be an object"))?;
        const KNOWN: [&str; 23] = [
            "character",
            "seed",
            "act",
            "floor",
            "room",
            "encounter",
            "hp",
            "max_hp",
            "gold",
            "energy_master",
            "master_hand_size",
            "deck",
            "relics",
            "potion_slots",
            "potions",
            "rng_counters",
            "card_blizz_randomizer",
            "blizzard_potion_mod",
            "stop",
            "ascension",
            "node",
            "survival",
            "final_act",
        ];
        if let Some(k) = obj.keys().find(|k| !KNOWN.contains(&k.as_str())) {
            return Err(bad(&format!("unknown spec field {k:?}")));
        }
        let int = |k: &str| -> Result<i64, SpecError> {
            obj.get(k)
                .and_then(Value::as_i64)
                .ok_or_else(|| bad(&format!("missing or non-integer {k}")))
        };
        let i32_ = |k: &str| -> Result<i32, SpecError> {
            i32::try_from(int(k)?).map_err(|_| bad(&format!("{k} out of int range")))
        };
        let opt_i32 = |k: &str, d: i32| -> Result<i32, SpecError> {
            match obj.get(k) {
                None => Ok(d),
                Some(_) => i32_(k),
            }
        };
        // `room`: one of the three combat rooms, anything else a `bad_request`; `stop`: the
        // reserved value is `unsupported`, anything else a `bad_request` (protocol.md §4.5).
        let room = match obj.get("room") {
            None => return Err(bad("missing room")),
            Some(r) => r.as_str().and_then(SpecRoom::from_name).ok_or_else(|| {
                bad(&format!(
                    "room {r} must be \"monster\", \"elite\" or \"boss\""
                ))
            })?,
        };
        // `stop`: the three protocol values (`none` since M5); anything else is a `bad_request`.
        let stop = match obj.get("stop") {
            None => Stop::CombatEnd,
            Some(s) => match s.as_str().and_then(Stop::from_protocol_name) {
                Some(st) => st,
                None => {
                    return Err(bad(&format!(
                        "stop {s} must be \"combat_end\", \"act_end\" or \"none\""
                    )));
                }
            },
        };
        let node = match obj.get("node") {
            None => None,
            Some(n) => {
                only_keys(n, "node", &["x", "y"])?;
                let coord = |k: &str| -> Result<i32, SpecError> {
                    n.get(k)
                        .and_then(Value::as_i64)
                        .and_then(|x| i32::try_from(x).ok())
                        .ok_or_else(|| bad(&format!("node.{k} must be an int")))
                };
                Some((coord("x")?, coord("y")?))
            }
        };
        // `encounter`: required in every room but the rest site, which has none (HL-ENG).
        let encounter = if room.has_fight() {
            let enc = obj
                .get("encounter")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("missing encounter"))?;
            EncounterId::from_java_id(enc)
                .ok_or_else(|| bad(&format!("unknown encounter {enc:?}")))?
        } else {
            if obj.contains_key("encounter") {
                return Err(bad(
                    "room \"rest\" takes no encounter (a rest site has no fight)",
                ));
            }
            NO_ENCOUNTER
        };
        // `final_act` (HL-ENG): an object of exactly the three keys, each a bool.
        let final_act = match obj.get("final_act") {
            None => None,
            Some(f) => {
                only_keys(f, "final_act", &["emerald", "ruby", "sapphire"])?;
                let key = |k: &str| -> Result<bool, SpecError> {
                    f.get(k)
                        .and_then(Value::as_bool)
                        .ok_or_else(|| bad(&format!("final_act.{k} must be a bool")))
                };
                Some(FinalActKeys {
                    ruby: key("ruby")?,
                    emerald: key("emerald")?,
                    sapphire: key("sapphire")?,
                })
            }
        };
        // `character`: a `PlayerClass` name; absent is the Ironclad (the oracle: the profile's).
        let character = match obj.get("character") {
            None => PlayerClass::Ironclad,
            Some(c) => character_from_json(c).map_err(|m| bad(&m))?,
        };
        let mut deck = Vec::new();
        for e in obj
            .get("deck")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("missing deck"))?
        {
            only_keys(e, "deck entry", &["id", "upgrades", "misc"])?;
            let id = e
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("deck entry without id"))?;
            let id =
                CardId::from_java_id(id).ok_or_else(|| bad(&format!("unknown card {id:?}")))?;
            deck.push(DeckEntry {
                id,
                upgrades: opt_int32(e, "deck", "upgrades")?.unwrap_or(0),
                misc: opt_int32(e, "deck", "misc")?.unwrap_or(0),
            });
        }
        let mut relics = Vec::new();
        for e in obj
            .get("relics")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("missing relics"))?
        {
            if e.get("f").is_some() {
                return Err(bad("relic \"f\" is reserved in v1"));
            }
            only_keys(
                e,
                "relic entry",
                &["id", "counter", "used_up", "grayscale", "card"],
            )?;
            let id = e
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("relic entry without id"))?;
            let id =
                RelicId::from_java_id(id).ok_or_else(|| bad(&format!("unknown relic {id:?}")))?;
            relics.push(RelicEntry {
                id,
                counter: opt_int32(e, "relic", "counter")?,
                used_up: opt_bool(e, "relic", "used_up")?,
                grayscale: opt_bool(e, "relic", "grayscale")?,
                card: opt_int32(e, "relic", "card")?,
            });
        }
        let mut potions = Vec::new();
        for e in obj
            .get("potions")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("missing potions"))?
        {
            if e.is_null() {
                potions.push(None);
            } else {
                only_keys(e, "potion entry", &["id"])?;
                let id = e
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("potion without id"))?;
                potions.push(Some(
                    PotionId::from_java_id(id)
                        .ok_or_else(|| bad(&format!("unknown potion {id:?}")))?,
                ));
            }
        }
        let mut rng_counters = [0i32; 7];
        if let Some(c) = obj.get("rng_counters") {
            let c = c
                .as_object()
                .ok_or_else(|| bad("rng_counters must be an object"))?;
            for (k, v) in c {
                let i = RUN_LEVEL_STREAMS
                    .iter()
                    .position(|s| s.java_name() == k)
                    .ok_or_else(|| bad(&format!("unknown stream {k:?}")))?;
                rng_counters[i] = v
                    .as_i64()
                    .and_then(|c| i32::try_from(c).ok())
                    .ok_or_else(|| bad(&format!("rng_counters.{k} must be an int")))?;
            }
        }
        let spec = CombatSpec {
            seed: int("seed")?,
            act: i32_("act")?,
            floor: i32_("floor")?,
            room,
            encounter,
            hp: i32_("hp")?,
            max_hp: i32_("max_hp")?,
            gold: i32_("gold")?,
            energy_master: i32_("energy_master")?,
            master_hand_size: i32_("master_hand_size")?,
            deck,
            relics,
            potion_slots: i32_("potion_slots")?,
            potions,
            rng_counters,
            card_blizz_randomizer: opt_i32("card_blizz_randomizer", 5)?,
            blizzard_potion_mod: opt_i32("blizzard_potion_mod", 0)?,
            ascension: opt_i32("ascension", 0)?,
            stop,
            node,
            survival: opt_bool(v, "spec", "survival")?.unwrap_or(false),
            final_act,
            character,
        };
        Ok(spec)
    }
}

/// A `character` value of a spec, a `new_run` or an export line's `run` (protocol.md §4.4-4.5):
/// the name of a `PlayerClass` constant (`IRONCLAD`, `THE_SILENT`, `DEFECT`, `WATCHER`), as the
/// pinned profile's `runtime.character` spells it. The error is the oracle's `bad_request` text
/// (`Proto.character`).
pub fn character_from_json(v: &Value) -> Result<PlayerClass, String> {
    v.as_str()
        .and_then(PlayerClass::from_java_name)
        .ok_or_else(|| {
            let names: Vec<&str> = PlayerClass::ALL.iter().map(|c| c.java_name()).collect();
            format!("character must be one of {}", names.join(", "))
        })
}

/// A deck, relic or potion entry must be an object with only the protocol's keys (protocol.md
/// §2: unknown fields are a `bad_request`).
fn only_keys(e: &Value, what: &str, known: &[&str]) -> Result<(), SpecError> {
    let obj = e
        .as_object()
        .ok_or_else(|| SpecError::BadRequest(format!("{what} must be an object")))?;
    match obj.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(SpecError::BadRequest(format!("unknown {what} field {k:?}"))),
        None => Ok(()),
    }
}

/// An optional int field of a deck or relic entry: absent is `None`; anything but a Java
/// `int` is a `bad_request` (protocol.md §9.2: an ill-typed field is never truncated).
fn opt_int32(e: &Value, what: &str, k: &str) -> Result<Option<i32>, SpecError> {
    match e.get(k) {
        None => Ok(None),
        Some(v) => v
            .as_i64()
            .and_then(|x| i32::try_from(x).ok())
            .map(Some)
            .ok_or_else(|| SpecError::BadRequest(format!("{what} {k} must be an int"))),
    }
}

/// An optional bool field of a relic entry.
fn opt_bool(e: &Value, what: &str, k: &str) -> Result<Option<bool>, SpecError> {
    match e.get(k) {
        None => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| SpecError::BadRequest(format!("{what} {k} must be a bool"))),
    }
}

/// Runs the SetupOp script (protocol.md §4.5) on a fresh game and returns it right after step
/// 6's room transition (the caller settles to the first decision). The traces `trace` asks for
/// start at step 6 (docs/contracts/traces.md §1). Exact content: [`start_combat_in`] with no
/// mask.
pub fn start_combat(spec: &CombatSpec, trace: TraceOpts) -> Result<Game, SpecError> {
    start_combat_in(spec, None, trace)
}

/// [`start_combat`] under the episode's `content` (protocol.md §4.3.1): `None` is exact content;
/// a mask refuses the spec as O9 does (`ContentMask::spec_refusal`, `unsupported`) and filters
/// the dungeon's card pools before step 6 (`Game::content_mask`), where the oracle's `scenario`
/// filters them too (java/oracle/src/sts/oracle/O9.java `filterCardPools`).
///
/// With `spec.stop == act_end` (M3) the game is an act started at the spec's map node: both
/// sides build the run's Exordium (map, lists, pools) at the spec's `ascension` with a played
/// run's start rules (`Runs.embark(seed, ascension, run = true, mask)`, [`Game::new_run`]) before
/// the SetupOp, whose step 0 leaves the constructor's streams where they are unless the spec
/// names a nonzero counter (notes/archive/m3.review.md items 1 (b) and 18), and step 6 enters the node
/// `AbstractDungeon.map.get(y).get(x)` (or the boss node) with `firstRoomChosen = true` and the
/// node pushed on the path (java/oracle/src/sts/oracle/Scenario.java `enter`). Since M5 `stop =
/// none` starts an act the same way, and an act start at Act 2 or 3 builds the run's later acts
/// after its Exordium, in order and without play (`dungeons::build_acts_through`, the oracle's
/// `Runs.buildActsThrough`), so its node is on that act's map.
pub fn start_combat_in(
    spec: &CombatSpec,
    content: Option<&ContentMask>,
    trace: TraceOpts,
) -> Result<Game, SpecError> {
    let g = build_run_game(spec, content)?;
    Ok(setup_and_enter(g, spec, content, trace))
}

/// Steps 0-5 of the SetupOp script ([`start_combat_in`] without the transition): the game with
/// the spec's player, deck, relics, potions and lists, before any room. The out-of-combat unit
/// tests build their rooms on this (an event room, Neow).
pub fn setup_game(spec: &CombatSpec, content: Option<&ContentMask>) -> Result<Game, SpecError> {
    let mut g = build_run_game(spec, content)?;
    setup_steps(&mut g, spec, content);
    Ok(g)
}

/// The spec validated and the game built before the SetupOp: `Game::new_run` (the run's
/// dungeon), with the act start's node check (protocol.md §4.5).
fn build_run_game(spec: &CombatSpec, content: Option<&ContentMask>) -> Result<Game, SpecError> {
    spec.validate()?;
    if let Some(r) = content.and_then(|m| m.spec_refusal(spec)) {
        return Err(SpecError::Unsupported(r));
    }
    // The run's dungeon (`Runs.embarkNow` in the oracle: map, monster lists, boss, event and
    // shrine lists, card and potion pools, relic pools; track A's `Game::new_run`), which canonical
    // format 2 dumps (`run`) at every decision. Every scenario builds it with a played run's start
    // rules (the oracle's `Runs.embarkNow(seed, level, run = true, mask)`: `relicsToRemoveOnStart`
    // cleared, then the mask's relics), so the list is a function of the run on both sides (a
    // JVM's first `run = false` embark kept Boot's warm-up relics in it). An act start builds it as
    // the row's run was built (protocol.md §4.5): at the spec's level (the map's elite count grows
    // × 1.6 from A1, `generateMap`; the level's run-start effects on the deck, HP and potion slots
    // are overwritten by steps 2 and 4) and under `content` (the O9 filter points, DESIGN §7.8: the
    // masked relics in `relicsToRemoveOnStart`, the pools and lists at `BlightHelper.initialize`,
    // the one-time events, every monster-list roll; the oracle arms the same points for an
    // `act_end` scenario, `O9.arm`, `O9.atBlightInitialize`). A `combat_end` scenario builds it at
    // the glue's level 0 (step 1 sets the spec's) and unfiltered on both sides (its card pools are
    // filtered by their readers through `Game::content_mask`, the oracle's `O9.filterCardPools`),
    // and the engine skips its map (`dungeons::new_run_without_map`: not dumped, not read in a
    // combat); step 0 then normalises the streams the constructor drew on, `mapRng` included, so
    // nothing of it changes a combat: format 2 dumps its lists and pools.
    let g = if spec.act_start() {
        // M5 track D: an act start at Act 2 or 3 builds the later acts in order, without play
        // (each constructor under the mask; `spec_refusal` checked that each can be built); at
        // Act 4 (HL-ENG) TheEnding after them.
        act_start_run(spec, content)
    } else {
        // The combat scenario's run without its map: nothing at a decision reads or dumps it, and
        // step 0 re-seeds `mapRng` (`dungeons::new_run_without_map`).
        crate::dungeons::new_run_without_map_as(spec.character, spec.seed)
    };
    if let Some(e) = &g.error {
        // A mask that closes Act 1 (`spec_refusal` rule 2 refuses it first; DESIGN §7.8).
        return Err(SpecError::Unsupported(format!("{e:?}")));
    }
    // An act start's node must hold a room of the spec's class, checked once the map exists
    // and before the SetupOp changes anything (the oracle's `Scenario.checkNode`, a
    // `bad_request` with the same words; protocol.md §4.5).
    if spec.act_start()
        && spec.room != SpecRoom::Boss
        && let Some((x, y)) = spec.node
    {
        let want = spec.room.new_room().class;
        let simple = |c: RoomClass| c.java_class().rsplit('.').next().unwrap_or("");
        match g.map.get(x, y).and_then(|n| n.room) {
            None => {
                return Err(SpecError::BadRequest(format!(
                    "node ({x}, {y}) has no room"
                )));
            }
            Some(c) if c != want => {
                return Err(SpecError::BadRequest(format!(
                    "node ({x}, {y}) is a {}, the spec's room is \"{}\" (a {})",
                    simple(c),
                    spec.room.name(),
                    simple(want)
                )));
            }
            Some(_) => {}
        }
    }
    Ok(g)
}

/// The run an act start builds before its SetupOp (protocol.md §4.5): the spec's seed at its
/// level under `content`, with the final act and the keys of [`CombatSpec::final_act`] set at the
/// `CHAR_SELECT` point (`dungeons::new_run_final_act`; off without them), then the later acts
/// up to the spec's without play (`dungeons::build_acts_through`: TheCity, TheBeyond and, for an
/// Act-4 start, TheEnding). The node rule reads this game's map (the env's `act::start_act_in`,
/// the lockstep driver's `scenario::start_node`), so it is the map the start enters. Check
/// `g.error` (a mask that closes an act it builds).
pub fn act_start_run(spec: &CombatSpec, content: Option<&ContentMask>) -> Game {
    let fa = spec
        .final_act
        .map(FinalActKeys::to_final_act)
        .unwrap_or_default();
    let mut g = crate::dungeons::new_run_as(
        spec.character,
        spec.seed,
        spec.ascension,
        content,
        TraceOpts::default(),
        fa,
    );
    crate::dungeons::build_acts_through(&mut g, spec.act);
    g
}

/// SetupOp steps 0-5 (protocol.md §4.5) on `g`: the streams, act and floor, the deck, relics,
/// HP, gold, potions and the forced encounter; no room yet.
fn setup_steps(g: &mut Game, spec: &CombatSpec, content: Option<&ContentMask>) {
    // The run was embarked as the spec's class (`build_run_game`; the oracle's `Runs.embarkNow`
    // with the spec's `character`): no step overwrites it. A fresh `Game::new` is an Ironclad's.
    debug_assert_eq!(
        g.player.class, spec.character,
        "the SetupOp runs on a run of the spec's character"
    );
    g.cfg.stop = spec.stop;
    g.cfg.survival = spec.survival;
    // 0. Normalise the run-level RNG as loadSeeds would: new Random(seed, counter), and mapRng.
    // An act start keeps the constructor's streams instead (a fresh run that reached this floor:
    // `monsterRng` and `relicRng` stand after the lists' and pools' draws, `mapRng` after the
    // map's; notes/archive/m3.review.md item 1 (b)), unless the spec names a nonzero counter: then the
    // whole step runs as for a combat scenario (protocol.md §4.5).
    if !spec.act_start() || spec.names_rng_counters() {
        for (s, &c) in RUN_LEVEL_STREAMS.iter().zip(spec.rng_counters.iter()) {
            *g.rng.get_mut(*s) = StsRandom::with_counter(spec.seed, c);
        }
        g.rng.map = StsRandom::new(spec.seed.wrapping_add(spec.act as i64));
    }
    g.rng.card_blizz_randomizer = spec.card_blizz_randomizer;
    g.know.visible_rarity_offset = Some(spec.card_blizz_randomizer);
    g.rng.blizzard_potion_mod = spec.blizzard_potion_mod;
    // 1. act and floor (the transition increments the floor), and the ascension level, which
    // the monsters of step 6 read (their HP, damage and moves) and nothing before step 6 does.
    g.act_num = spec.act;
    g.floor_num = spec.floor - 1;
    g.ascension_level = spec.ascension;
    // The act's `initializeLevelSpecificChances()` values (read by the rewards, M3; Acts 2 and
    // 3's `cardUpgradedChance` differs, J:dungeons/TheCity.java:77-81,
    // J:dungeons/TheBeyond.java:74-78, which the oracle's step 1 sets too). No chance is dumped,
    // and a `combat_end` episode ends before any reward reads one.
    g.chances = LevelChances::for_act(spec.act, spec.ascension);
    // 2. the master deck.
    g.player.master_deck.clear();
    for d in &spec.deck {
        let c = card_library::get_copy(&g.player, d.id, d.upgrades, d.misc, &mut g.ids);
        g.player.master_deck.push(c);
    }
    // 3. relics: instantObtain(p, slot = index, callOnEquip = false), then the explicit fields.
    g.player.relics.clear();
    for (slot, e) in spec.relics.iter().enumerate() {
        let mut r = Relic::make_copy(e.id);
        // instantObtain (J:relics/AbstractRelic.java:210-243): a Circlet while one is held
        // increments the held one's counter and is discarded (:211-217): the oracle's step 3
        // then writes the entry's explicit counter and flags on the discarded object, so they
        // are lost on both sides. Otherwise isDone, isObtained and the slot.
        if e.id == RelicId::Circlet
            && let Some(circ) = g
                .player
                .relics
                .iter_mut()
                .find(|h| h.id == RelicId::Circlet)
        {
            circ.counter = circ.counter.wrapping_add(1);
            continue;
        }
        r.is_done = true;
        r.is_obtained = true;
        // After a dropped Circlet the entry index runs ahead of the list (Java's `add`), so the
        // explicit fields go to the object just placed, not to `relics[slot]`.
        let at = if slot >= g.player.relics.len() {
            g.player.relics.push(r);
            g.player.relics.len() - 1
        } else {
            g.player.relics[slot] = r;
            slot
        };
        let r = &mut g.player.relics[at];
        if let Some(c) = e.counter {
            r.counter = c;
        }
        if let Some(u) = e.used_up {
            r.used_up = u;
        }
        if let Some(gs) = e.grayscale {
            r.grayscale = gs;
        }
        // The bottled card (`card`, the save loader's way, J:core/CardCrawlGame.java:992-1043):
        // the deck card's flag and the relic's `card` field; the oracle's step 3 alike.
        if let Some(k) = e.card {
            relics::bottle_master_card(g, at, k as usize);
        }
    }
    // An act start (the Fable review's B3): the row's relics leave the five pools, as in the
    // row's own run every held relic left its pool when it was dealt (`returnRandomRelicKey`'s
    // `remove(0)`, J:dungeons/AbstractDungeon.java:780-803; the shop's `returnRandomRelicEnd`,
    // :730-744) and as a later act's `initializeRelicList` removes the held relics (:1311-1336):
    // otherwise a chest, an elite or a shop could deal a second copy. By value, once per pool,
    // after the constructor's shuffles (no draw moves); the oracle's `Scenario.setUp` step 3 does
    // the same.
    if spec.act_start() {
        for e in &spec.relics {
            let p = &mut g.relic_pools;
            for pool in [
                &mut p.common,
                &mut p.uncommon,
                &mut p.rare,
                &mut p.boss,
                &mut p.shop,
            ] {
                if let Some(i) = pool.iter().position(|&x| x == e.id) {
                    pool.remove(i);
                }
            }
        }
    }
    g.player.energy_master = spec.energy_master;
    g.player.master_hand_size = spec.master_hand_size;
    // 4. HP, gold, potions. A survival spec's player has SURVIVAL_HP of both in place of the
    // spec's (protocol.md §4.5 `survival`; the oracle's step 4 alike).
    if spec.survival {
        g.player.c.max_hp = crate::game::SURVIVAL_HP;
        g.player.c.hp = crate::game::SURVIVAL_HP;
    } else {
        g.player.c.max_hp = spec.max_hp;
        g.player.c.hp = spec.hp;
    }
    g.player.c.gold = spec.gold;
    g.player.potion_slots = spec.potion_slots;
    // One `PotionSlot` or `PotionHelper.getPotion(id)` per slot, each `setAsObtained(slot)`: the
    // slot is the index (its `isObtained` is display state). After the relics, so that
    // `initializeData` sees Sacred Bark (`potions::get_potency`).
    g.player.potions.clear();
    for p in &spec.potions {
        g.player.potions.push(p.map(potions::new));
    }
    // 5. force the encounter where the room's `onPlayerEntry` reads it.
    match spec.room {
        SpecRoom::Monster => {
            g.monster_list.insert(0, spec.encounter);
            g.det.monster.note_forced(spec.encounter);
        }
        SpecRoom::Elite => {
            g.elite_monster_list.insert(0, spec.encounter);
            g.det.elite.note_forced(spec.encounter);
        }
        SpecRoom::Boss => {
            // An act start at Act 2 or 3 (M5 track D) moves the encounter to the head of the act's
            // list (removed first where the list has it), so the list keeps the run's length:
            // Act 3's is read again after the fight (A20's double boss needs two left,
            // J:ui/buttons/ProceedButton.java:104). Act 1's (M3) and every combat scenario's
            // insert. The oracle's `Scenario.setUp` step 5 alike.
            if spec.act_start()
                && spec.act >= 2
                && let Some(i) = g.boss_list.iter().position(|&b| b == spec.encounter)
            {
                g.boss_list.remove(i);
            }
            g.boss_list.insert(0, spec.encounter);
            g.boss_key = Some(spec.encounter);
            g.det.boss.forced = Some(spec.encounter); // not Java: `crate::determinize`'s record
        }
        // TheEnding's rest site (HL-ENG): no fight to force.
        SpecRoom::Rest => {}
    }
    // O9: the card pools lose the masked-off cards (the new run's dungeon built its pools from
    // full content; nothing reads them before step 6).
    g.content_mask = content.cloned();
}

/// SetupOp steps 0-6 (protocol.md §4.5) on `g`, a game whose run was just built (or a fresh
/// `Game::new`), then step 6's room transition into the spec's room (or, for `act_end`, its map
/// node). Returns the game right after the transition; the caller settles.
pub fn setup_and_enter(
    mut g: Game,
    spec: &CombatSpec,
    content: Option<&ContentMask>,
    trace: TraceOpts,
) -> Game {
    setup_steps(&mut g, spec, content);
    // 6. nextRoomTransition() into the room's new object: the traces start here. The oracle's
    // map node (`new MapRoomNode(0, floor - 1)`, or the boss node `(-1, 15)` on BOSS_FLOOR) is
    // inert for a combat (combat code reads only its room and `hasEmeraldKey`, false on a new
    // node, never its x or y; protocol.md §4.5 step 6) and dumped as `run.curr_map_node`
    // (canonical format 2). With `act_end` the node is the spec's (`map.get(y).get(x)`, or the
    // boss node), entered as a map click would (J:map/MapRoomNode.java:182-203 and
    // DungeonMap.java:64-86: `firstRoomChosen`, the path entry). The transition's
    // `setCurrMapNode` builds the room from `next_room_class` and keeps the coordinates. A boss
    // spec takes the boss node on BOSS_FLOOR and in an act start (whose path entry is the boss
    // click's), as the oracle's `Scenario.enter` does; a combat scenario's boss room on an
    // earlier floor (the older files' floor-15 bosses) keeps `(0, floor - 1)` (found by the
    // format-2 flip's fixture re-record, x6/death_after_last_monster_dies). In Acts 2 and 3 the
    // inert node is on the act's own map row, `(0, floor - 18)` or `(0, floor - 35)`
    // ([`map_row`]), and the boss floor is 33 or 50 ([`boss_floor`]). An Act-4 boss (the Heart) is
    // on the boss node on every floor it may name ([`ACT4_FLOORS`]), as TheEnding's boss click
    // builds it (J:map/DungeonMap.java:61-86); Act 4's other rooms keep `(0, floor - 52)`.
    let row = map_row(spec.act, spec.floor);
    let node = match (spec.room, spec.node) {
        // An Act-4 act start (HL-ENG) enters TheEnding's rest site as its first map click would
        // (J:map/MapRoomNode.java:182-203), the map's own node with its RestRoom.
        (SpecRoom::Rest, _) => ACT4_REST_NODE,
        (SpecRoom::Boss, _)
            if spec.floor == boss_floor(spec.act) || spec.act_start() || spec.act == 4 =>
        {
            BOSS_NODE
        }
        (SpecRoom::Boss, _) => (0, row),
        (_, Some(n)) => n,
        (_, None) => (0, row),
    };
    if spec.act_start() {
        g.first_room_chosen = true;
        let entry = if spec.room == SpecRoom::Boss {
            BOSS_PATH_ENTRY
        } else {
            node
        };
        g.path_x.push(entry.0);
        g.path_y.push(entry.1);
    }
    g.trace.reset(trace);
    g.next_room = Some(node);
    g.next_room_class = Some(spec.room.new_room().class);
    abstract_dungeon::next_room_transition(&mut g);
    g
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:rooms/MonsterRoomElite.java:19-26, 57-66; rooms/MonsterRoomBoss.java:12-30;
    //! dungeons/AbstractDungeon.java:1978-1996, 2129-2133): step 5 puts the encounter where the
    //! room's `onPlayerEntry` reads it, and step 6 enters that room's class.

    use super::*;
    use crate::rooms::RoomClass;

    #[test]
    fn rooms_of_the_acts_lists() {
        use EncounterId as E;
        for e in [E::GremlinNob, E::Lagavulin, E::Sentries3, E::ShieldAndSpear] {
            assert_eq!(SpecRoom::of_encounter(e), SpecRoom::Elite, "{e:?}");
        }
        for e in [E::TheGuardian, E::Hexaghost, E::SlimeBoss, E::TheHeart] {
            assert_eq!(SpecRoom::of_encounter(e), SpecRoom::Boss, "{e:?}");
        }
        for e in [
            E::Cultist,
            E::Looter,
            E::LagavulinEvent,
            E::ExordiumWildlife,
        ] {
            assert_eq!(SpecRoom::of_encounter(e), SpecRoom::Monster, "{e:?}");
        }
        for r in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            assert_eq!(SpecRoom::from_name(r.name()), Some(r));
        }
    }

    /// instantObtain's duplicate-Circlet short-circuit (J:relics/AbstractRelic.java:211-217): a
    /// second Circlet increments the held one's counter and is discarded, its entry's explicit
    /// counter with it (the oracle's step 3 writes it on the discarded object).
    #[test]
    fn a_second_circlet_increments_the_first_and_is_dropped() {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultists3);
        for c in [1, 6] {
            spec.relics.push(RelicEntry {
                id: RelicId::Circlet,
                counter: Some(c),
                used_up: None,
                grayscale: None,
                card: None,
            });
        }
        // An entry after the dropped one keeps its own explicit fields.
        spec.relics.push(RelicEntry {
            id: RelicId::Vajra,
            counter: Some(7),
            used_up: None,
            grayscale: None,
            card: None,
        });
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let circlets: Vec<&Relic> = g
            .player
            .relics
            .iter()
            .filter(|r| r.id == RelicId::Circlet)
            .collect();
        assert_eq!(circlets.len(), 1);
        assert_eq!(circlets[0].counter, 2);
        let vajra = g
            .player
            .relics
            .iter()
            .find(|r| r.id == RelicId::Vajra)
            .unwrap();
        assert_eq!(vajra.counter, 7);
        assert_eq!(g.player.relics.len(), 3);
    }

    /// An act start (`stop = act_end`) builds its run at the spec's level (the map's elite count,
    /// notes/archive/m3.review.md item 18) and keeps the constructor's streams (item 1 (b)): `monsterRng`
    /// and `relicRng` stand after the lists' and pools' draws, `mapRng` after the map's, as in a
    /// fresh run; a spec naming a nonzero counter gets step 0's normalisation instead; a
    /// `combat_end` scenario is normalised as before (protocol.md §4.5).
    #[test]
    fn act_starts_embark_at_the_rows_level_and_keep_the_constructors_streams() {
        let seed = 31;
        let a0 = Game::new_run(seed, 0, None);
        let a20 = Game::new_run(seed, 20, None);
        let elites = |g: &Game| {
            (0..g.map.height())
                .flat_map(|y| g.map.row(y).iter())
                .filter(|n| n.room == Some(RoomClass::MonsterRoomElite))
                .count()
        };
        assert!(
            elites(&a20) > elites(&a0),
            "the A20 map has more elite rooms"
        );
        assert!(a20.rng.get(Stream::RelicRng).counter > 0);
        assert!(a20.rng.get(Stream::MonsterRng).counter > 0);
        assert!(a20.rng.map.counter > 0);
        let mut act = CombatSpec::ironclad_starter(seed, EncounterId::JawWorm);
        act.floor = 1;
        act.stop = Stop::ActEnd;
        act.ascension = 20;
        act.node = a20.map.start_node(1, RoomClass::MonsterRoom);
        let g = start_combat(&act, TraceOpts::NONE).unwrap();
        assert_eq!(g.map, a20.map, "the row's level's map");
        assert_ne!(g.map, a0.map);
        assert_eq!(g.ascension_level, 20);
        for s in [Stream::RelicRng, Stream::MonsterRng] {
            assert_eq!(
                g.rng.get(s).counter,
                a20.rng.get(s).counter,
                "{s:?} where the constructor left it"
            );
        }
        assert_eq!(g.rng.map.counter, a20.rng.map.counter);
        assert_eq!(g.rng.get(Stream::CardRng).counter, 0);
        // The run's start rules: only the starter relic out of the pools (Prismatic Shard stays
        // in the shop pool), the spec's player over the level's run-start effects.
        assert_eq!(g.relics_to_remove_on_start, vec![RelicId::BurningBlood]);
        assert!(g.relic_pools.shop.contains(&RelicId::PrismaticShard));
        assert_eq!((g.player.c.hp, g.player.c.max_hp), (80, 80));
        assert_eq!(g.player.master_deck.len(), 10);
        assert_eq!(g.player.potion_slots, 3);
        // A nonzero counter: step 0 normalises every stream as for a combat scenario.
        let mut counted = act.clone();
        counted.rng_counters[3] = 7;
        assert!(counted.names_rng_counters() && !act.names_rng_counters());
        let g = start_combat(&counted, TraceOpts::NONE).unwrap();
        assert_eq!(g.rng.get(Stream::CardRng).counter, 7);
        assert_eq!(g.rng.get(Stream::RelicRng).counter, 0);
        assert_eq!(g.rng.map.counter, 0);
        assert_eq!(g.map, a20.map);
        // A combat scenario at A20: normalised, its run at level 0 (nothing of it observable).
        let mut combat = act.clone();
        combat.stop = Stop::CombatEnd;
        combat.node = None;
        let g = start_combat(&combat, TraceOpts::NONE).unwrap();
        assert_eq!(g.rng.get(Stream::RelicRng).counter, 0);
        assert_eq!(g.rng.get(Stream::MonsterRng).counter, 0);
        assert_eq!(g.rng.map.counter, 0);
        assert_eq!(g.ascension_level, 20);
    }

    /// `ascension` (protocol.md §4.5): optional with default 0, written only when nonzero (so
    /// an A0 spec is the bytes it was before the field existed), in `0..=20` (anything else a
    /// `bad_request`, as the oracle's Scenario refuses it), and set before step 6 builds the
    /// monsters, whose HP reads it (Jaw Worm: 40-44 at A0, 42-46 from A7,
    /// J:monsters/exordium/JawWorm.java:70-74).
    #[test]
    fn ascension_is_optional_bounded_and_set_before_the_monsters() {
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::JawWorm);
        let a0 = spec.to_json();
        assert!(a0.get("ascension").is_none());
        assert_eq!(CombatSpec::from_json(&a0).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.ascension_level, 0);
        let hp0 = g.mons.list[0].c.max_hp;
        spec.ascension = 20;
        let a20 = spec.to_json();
        assert_eq!(a20.get("ascension"), Some(&Value::Int(20)));
        assert_eq!(CombatSpec::from_json(&a20).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.ascension_level, 20);
        // The same monsterHpRng draw over the A7 range, two higher.
        assert_eq!(g.mons.list[0].c.max_hp, hp0 + 2);
        for bad in [-1, 21, i32::MIN, i32::MAX] {
            spec.ascension = bad;
            assert!(
                matches!(spec.validate(), Err(SpecError::BadRequest(_))),
                "{bad}"
            );
            assert!(matches!(
                start_combat(&spec, TraceOpts::NONE),
                Err(SpecError::BadRequest(_))
            ));
        }
        let Value::Obj(mut m) = a20 else {
            unreachable!()
        };
        for v in [Value::str("20"), Value::Bool(true), Value::Int(1 << 40)] {
            m.insert("ascension".into(), v);
            let r = CombatSpec::from_json(&Value::Obj(m.clone()));
            assert!(matches!(r, Err(SpecError::BadRequest(_))), "{r:?}");
        }
    }

    /// `floor` (protocol.md §4.5): `1..=MAX_FLOOR` in any room, and `BOSS_FLOOR` in a boss room
    /// only (Act 1's boss is on floor 16, past the map's 15 rows); anything else is a
    /// `bad_request`, as the oracle's Scenario refuses it. On floor 16 the transition increments
    /// `floorNum` to 16 and reseeds the per-floor streams with `seed + 16`
    /// (J:dungeons/AbstractDungeon.java:1855, 1864-1868).
    #[test]
    fn floor_16_only_in_a_boss_room() {
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::Hexaghost);
        for room in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            spec.room = room;
            for floor in [
                1,
                MAX_FLOOR,
                BOSS_FLOOR,
                BOSS_FLOOR + 1,
                0,
                -1,
                i32::MIN,
                i32::MAX,
            ] {
                spec.floor = floor;
                let ok = (1..=15).contains(&floor) || (floor == 16 && room == SpecRoom::Boss);
                match (spec.validate(), ok) {
                    (Ok(()), true) => {}
                    (Err(SpecError::BadRequest(m)), false) => {
                        assert!(m.starts_with(&format!("floor {floor} ")), "{m}");
                        assert!(matches!(
                            start_combat(&spec, TraceOpts::NONE),
                            Err(SpecError::BadRequest(_))
                        ));
                    }
                    (r, _) => panic!("{room:?} floor {floor}: {r:?}"),
                }
            }
        }
        spec.room = SpecRoom::Boss;
        spec.floor = BOSS_FLOOR;
        assert_eq!(CombatSpec::from_json(&spec.to_json()).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.floor_num, 16);
        assert_eq!(g.room.class, RoomClass::MonsterRoomBoss);
        assert_eq!(g.last_combat_metric_key, Some(EncounterId::Hexaghost));
        // miscRng: reseeded by the transition, which draws none of it.
        assert_eq!(g.rng.misc, StsRandom::new(11 + 16));
    }

    /// `act` 4 (protocol.md §4.5; A4-M, the floors A4-K's): a fight under `combat_end`, on
    /// TheEnding's real floors 52..=57 in any room ([`ACT4_FLOORS`]); an act start at Act 4 in a
    /// combat room is a `bad_request` (HL-ENG: it enters the rest site, `rest_site_starts`) before
    /// its node or floor is looked at. Step 1 sets `actNum` 4 and TheEnding's
    /// level chances (`LevelChances::for_act(4, asc)`); step 6 the inert node `(0, floor - 52)`, or
    /// the boss node for a boss room on any of its floors.
    #[test]
    fn act_4_combats_under_combat_end_only() {
        assert_eq!((*ACT4_FLOORS.start(), *ACT4_FLOORS.end()), (52, 57));
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::GremlinNob);
        spec.act = 4;
        for room in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            spec.room = room;
            for floor in [16, 50, 51, 52, 54, 55, 56, 57, 58, 66, 67] {
                spec.floor = floor;
                let ok = ACT4_FLOORS.contains(&floor);
                match (spec.validate(), ok) {
                    (Ok(()), true) => {}
                    (Err(SpecError::BadRequest(m)), false) => {
                        assert!(m.starts_with(&format!("floor {floor} ")), "{m}")
                    }
                    (r, _) => panic!("{room:?} floor {floor}: {r:?}"),
                }
            }
        }
        for stop in [Stop::ActEnd, Stop::Never] {
            let s = CombatSpec {
                floor: 52,
                room: SpecRoom::Monster,
                stop,
                node: Some((3, 0)),
                ..spec.clone()
            };
            assert_eq!(
                s.validate(),
                Err(SpecError::BadRequest(
                    "an act start at act 4 enters TheEnding's rest site (room \"rest\")".into()
                )),
                "{stop:?}"
            );
        }
        for asc in [0, 12, 20] {
            spec.ascension = asc;
            spec.room = SpecRoom::Elite;
            spec.floor = 54 + i32::from(asc >= 20);
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!((g.act_num, g.floor_num), (4, spec.floor));
            assert_eq!(g.room.class, RoomClass::MonsterRoomElite);
            assert_eq!(g.curr_map_node, (0, spec.floor - 52));
            assert_eq!(g.chances, LevelChances::for_act(4, asc));
            assert_eq!(
                g.chances,
                crate::dungeons::the_ending::level_specific_chances(asc)
            );
            spec.room = SpecRoom::Boss;
            spec.floor = 55 + i32::from(asc >= 20);
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(g.room.class, RoomClass::MonsterRoomBoss);
            assert_eq!(g.curr_map_node, BOSS_NODE);
        }
    }

    /// `act` 2 (protocol.md §4.5): under `combat_end` only, on the act's rows 18..=32 in any
    /// room and its boss floor 33 in a boss room; Act 5 `unsupported`. Step 1 sets `actNum`, the
    /// act's level chances (TheCity's `cardUpgradedChance`, J:dungeons/TheCity.java:77-81), step 6
    /// the inert node on the act's own row `(0, floor - 18)`, or the boss node on floor 33; the
    /// per-floor streams are reseeded with `seed + floor` as on any floor.
    #[test]
    fn act_2_combats_on_the_acts_floors() {
        assert_eq!((first_floor(1), boss_floor(1)), (1, BOSS_FLOOR));
        assert_eq!((first_floor(2), boss_floor(2)), (18, 33));
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::GremlinNob);
        spec.act = 2;
        for room in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            spec.room = room;
            for floor in [1, 16, 17, 18, 25, 32, 33, 34, 35] {
                spec.floor = floor;
                let ok = (18..=32).contains(&floor) || (floor == 33 && room == SpecRoom::Boss);
                match (spec.validate(), ok) {
                    (Ok(()), true) => {}
                    (Err(SpecError::BadRequest(m)), false) => {
                        assert!(m.starts_with(&format!("floor {floor} ")), "{m}")
                    }
                    (r, _) => panic!("{room:?} floor {floor}: {r:?}"),
                }
            }
        }
        for act in [5, 0] {
            let s = CombatSpec {
                act,
                floor: 20,
                room: SpecRoom::Monster,
                ..spec.clone()
            };
            assert!(
                matches!(s.validate(), Err(SpecError::Unsupported(_))),
                "act {act}"
            );
        }
        // An act start at Act 2 (M5 track D): its node is on the act's row, `floor - 18`.
        for stop in [Stop::ActEnd, Stop::Never] {
            let s = CombatSpec {
                floor: 20,
                room: SpecRoom::Monster,
                stop,
                node: Some((0, 2)),
                ..spec.clone()
            };
            assert_eq!(s.validate(), Ok(()), "{stop:?}");
            let s = CombatSpec {
                node: Some((0, 19)),
                ..s
            };
            assert_eq!(
                s.validate(),
                Err(SpecError::BadRequest(
                    "node y 19 must be floor - 18 (2)".to_string()
                ))
            );
        }
        spec.room = SpecRoom::Elite;
        spec.floor = 20;
        spec.ascension = 12;
        assert_eq!(CombatSpec::from_json(&spec.to_json()).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!((g.act_num, g.floor_num), (2, 20));
        assert_eq!(g.curr_map_node, (0, 2));
        assert_eq!(g.chances.card_upgraded, 0.125);
        assert_eq!(g.room.class, RoomClass::MonsterRoomElite);
        assert_eq!(g.rng.misc, StsRandom::new(11 + 20));
        spec.ascension = 0;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.chances.card_upgraded, 0.25);
        // The boss floor, and a boss room on a row (the inert node).
        spec.room = SpecRoom::Boss;
        spec.encounter = EncounterId::Hexaghost;
        spec.floor = 33;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!((g.floor_num, g.curr_map_node), (33, BOSS_NODE));
        spec.floor = 32;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.curr_map_node, (0, 14));
    }

    /// SetupOp step 5 at an Act-3 boss start (M5 track D; the oracle's `Scenario.setUp` alike):
    /// the encounter moves to the head of TheBeyond's boss list, removed first where the list holds
    /// it, so the list keeps the run's three entries and A20's double boss sees two after the
    /// fight (J:ui/buttons/ProceedButton.java:104). The jar's answer for this run (seed 77 at A20,
    /// Awakened One; the act-start probe of the entry-2 report) is `[Donu and Deca, Time Eater]`
    /// once the boss room's entry has removed the head (J:rooms/MonsterRoomBoss.java:19-22).
    /// Called below `validate` (which refuses the unported boss), on the run an act start builds.
    #[test]
    fn an_act_3_boss_start_moves_the_encounter_to_the_head() {
        let mut g = Game::new_run(77, 20, None);
        crate::dungeons::build_acts_through(&mut g, 3);
        assert_eq!(g.boss_list.len(), 3);
        assert!(g.boss_list.contains(&EncounterId::AwakenedOne));
        let mut spec = CombatSpec::ironclad_starter(77, EncounterId::AwakenedOne);
        spec.act = 3;
        spec.floor = boss_floor(3);
        spec.room = SpecRoom::Boss;
        spec.stop = Stop::Never;
        spec.ascension = 20;
        setup_steps(&mut g, &spec, None);
        assert_eq!(
            g.boss_list,
            [
                EncounterId::AwakenedOne,
                EncounterId::DonuAndDeca,
                EncounterId::TimeEater
            ]
        );
        assert_eq!(g.boss_key, Some(EncounterId::AwakenedOne));
        // A combat scenario (and Act 1's act start, M3) inserts: the list grows.
        let mut g = Game::new_run(77, 20, None);
        crate::dungeons::build_acts_through(&mut g, 3);
        spec.stop = Stop::CombatEnd;
        setup_steps(&mut g, &spec, None);
        assert_eq!(g.boss_list.len(), 4);
        assert_eq!(g.boss_list[0], EncounterId::AwakenedOne);
    }

    /// `act` 3 (protocol.md §4.5; M5): on the act's rows 35..=49 in any room and its boss floor 50
    /// in a boss room; an act start's node on the act's row `floor - 35` (track D). Under
    /// `combat_end` step 1 sets `actNum` and TheBeyond's level chances
    /// (`cardUpgradedChance` 0.5, 0.25 from A12: J:dungeons/TheBeyond.java:74-78), step 6 the
    /// inert node on the act's own row `(0, floor - 35)`, or the boss node on floor 50; the
    /// per-floor streams are reseeded with `seed + floor` as on any floor.
    #[test]
    fn act_3_combats_on_the_acts_floors() {
        assert_eq!((first_floor(3), boss_floor(3)), (35, 50));
        assert_eq!((map_row(3, 35), map_row(3, 49)), (0, 14));
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::GremlinNob);
        spec.act = 3;
        for room in [SpecRoom::Monster, SpecRoom::Elite, SpecRoom::Boss] {
            spec.room = room;
            for floor in [1, 16, 18, 33, 34, 35, 42, 49, 50, 51, 52] {
                spec.floor = floor;
                let ok = (35..=49).contains(&floor) || (floor == 50 && room == SpecRoom::Boss);
                match (spec.validate(), ok) {
                    (Ok(()), true) => {}
                    (Err(SpecError::BadRequest(m)), false) => {
                        assert!(m.starts_with(&format!("floor {floor} ")), "{m}")
                    }
                    (r, _) => panic!("{room:?} floor {floor}: {r:?}"),
                }
            }
        }
        for stop in [Stop::ActEnd, Stop::Never] {
            let s = CombatSpec {
                floor: 37,
                room: SpecRoom::Monster,
                stop,
                node: Some((0, 2)),
                ..spec.clone()
            };
            assert_eq!(s.validate(), Ok(()), "act 3 {stop:?}");
            let s = CombatSpec { node: None, ..s };
            assert!(
                matches!(s.validate(), Err(SpecError::BadRequest(_))),
                "act 3 {stop:?} without a node"
            );
        }
        spec.room = SpecRoom::Elite;
        spec.floor = 37;
        spec.ascension = 12;
        assert_eq!(CombatSpec::from_json(&spec.to_json()).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!((g.act_num, g.floor_num), (3, 37));
        assert_eq!(g.curr_map_node, (0, 2));
        assert_eq!(g.chances.card_upgraded, 0.25);
        assert_eq!(g.room.class, RoomClass::MonsterRoomElite);
        assert_eq!(g.rng.misc, StsRandom::new(11 + 37));
        spec.ascension = 11;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.chances.card_upgraded, 0.5);
        // The boss floor, and a boss room on a row (the inert node).
        spec.room = SpecRoom::Boss;
        spec.encounter = EncounterId::Hexaghost;
        spec.floor = 50;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!((g.floor_num, g.curr_map_node), (50, BOSS_NODE));
        spec.floor = 49;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(g.curr_map_node, (0, 14));
    }

    /// `final_act` (protocol.md §4.5; HL-ENG): an object of exactly the three keys, each a
    /// bool, written only when set (every spec with the final act off is the same bytes); an act
    /// start's only (a `bad_request` under `combat_end`); an Act-4 start's with the three keys.
    #[test]
    fn final_act_is_an_act_starts_object_of_three_keys() {
        let mut spec = CombatSpec::ironclad_starter(9, EncounterId::JawWorm);
        assert!(spec.to_json().get("final_act").is_none());
        spec.final_act = Some(FinalActKeys {
            ruby: true,
            emerald: false,
            sapphire: true,
        });
        let v = spec.to_json();
        assert_eq!(
            v.get("final_act").unwrap().to_canonical(),
            r#"{"emerald":false,"ruby":true,"sapphire":true}"#
        );
        assert_eq!(CombatSpec::from_json(&v).unwrap(), spec);
        assert_eq!(
            spec.validate(),
            Err(SpecError::BadRequest(
                "final_act needs stop \"act_end\" or \"none\" (an act start)".into()
            ))
        );
        spec.stop = Stop::Never;
        spec.node = Some((0, 0));
        assert_eq!(spec.validate(), Ok(()));
        let Value::Obj(m) = v else { unreachable!() };
        for bad in [
            r#"{"ruby":true,"emerald":false}"#,
            r#"{"ruby":true,"emerald":false,"sapphire":1}"#,
            r#"{"ruby":true,"emerald":false,"sapphire":false,"door":true}"#,
            r#"true"#,
        ] {
            let mut m = m.clone();
            m.insert(
                "final_act".into(),
                crate::canonical::json::parse(bad).unwrap(),
            );
            let r = CombatSpec::from_json(&Value::Obj(m));
            assert!(matches!(r, Err(SpecError::BadRequest(_))), "{bad}: {r:?}");
        }
    }

    /// The rest site (protocol.md §4.5; HL-ENG): Act 4's act start and nothing else. `room`
    /// "rest" takes no `encounter` (refused when present, never written; the field holds
    /// [`NO_ENCOUNTER`]) and no `node`, is on floor 52 or 53 ([`ACT4_REST_FLOORS`]) and needs the
    /// final act with the three keys; every other Act-4 act start and every other rest spec is a
    /// `bad_request`.
    #[test]
    fn rest_site_starts() {
        let mut spec = CombatSpec::ironclad_starter(13, EncounterId::JawWorm);
        (spec.act, spec.floor, spec.room) = (4, 52, SpecRoom::Rest);
        spec.encounter = NO_ENCOUNTER;
        spec.stop = Stop::Never;
        spec.final_act = Some(FinalActKeys::ALL);
        assert_eq!(spec.validate(), Ok(()));
        let v = spec.to_json();
        assert!(v.get("encounter").is_none() && v.get("node").is_none());
        assert_eq!(v.get("room"), Some(&Value::str("rest")));
        assert_eq!(CombatSpec::from_json(&v).unwrap(), spec);
        let Value::Obj(m) = v else { unreachable!() };
        let mut with_enc = m.clone();
        with_enc.insert("encounter".into(), Value::str("Shield and Spear"));
        assert_eq!(
            CombatSpec::from_json(&Value::Obj(with_enc)),
            Err(SpecError::BadRequest(
                "room \"rest\" takes no encounter (a rest site has no fight)".into()
            ))
        );
        let refused = |s: &CombatSpec, want: &str| {
            assert_eq!(
                s.validate(),
                Err(SpecError::BadRequest(want.to_string())),
                "{s:?}"
            );
        };
        for floor in [51, 54, 57] {
            refused(
                &CombatSpec {
                    floor,
                    ..spec.clone()
                },
                &format!("floor {floor} not in 52..=53 for TheEnding's rest site"),
            );
        }
        assert_eq!(
            CombatSpec {
                floor: 53,
                ascension: 20,
                ..spec.clone()
            }
            .validate(),
            Ok(())
        );
        refused(
            &CombatSpec {
                act: 3,
                floor: 40,
                ..spec.clone()
            },
            "room \"rest\" is TheEnding's rest site (act 4 only)",
        );
        refused(
            &CombatSpec {
                stop: Stop::CombatEnd,
                ..spec.clone()
            },
            "room \"rest\" needs stop \"act_end\" or \"none\" (an act start: a rest site has no \
             fight)",
        );
        refused(
            &CombatSpec {
                node: Some(ACT4_REST_NODE),
                ..spec.clone()
            },
            "a rest spec takes no node (TheEnding's rest site (3, 0) is used)",
        );
        for fa in [
            None,
            Some(FinalActKeys::default()),
            Some(FinalActKeys {
                emerald: false,
                ..FinalActKeys::ALL
            }),
        ] {
            refused(
                &CombatSpec {
                    final_act: fa,
                    ..spec.clone()
                },
                "an act start at act 4 needs final_act with the three keys",
            );
        }
        refused(
            &CombatSpec {
                encounter: EncounterId::TheHeart,
                ..spec.clone()
            },
            "a rest spec holds no encounter",
        );
        // The content mask reads no encounter of a rest spec, only its acts (all four built).
        let mut m = ContentMask::implemented();
        assert_eq!(m.spec_refusal(&spec), None);
        m.set(
            crate::content::Family::Encounters,
            EncounterId::TheHeart.index(),
            false,
        );
        assert_eq!(m.spec_refusal(&spec), m.act4_closed());
        assert!(m.spec_refusal(&spec).is_some());
    }

    /// An Act-4 act start (HL-ENG): the run built at the level with the final act and the three
    /// keys (no burning elite in any act), Acts 2-3 and TheEnding without play (TheEnding's lists,
    /// map and `mapRng`), the SetupOp's player, and step 6 into TheEnding's rest site `(3, 0)`
    /// as the first map click: floor 52 (53), `firstRoomChosen`, one path entry; the campfire
    /// offers Rest and Smith (no Recall: the ruby key is held).
    #[test]
    fn an_act_4_start_enters_the_rest_site() {
        for (asc, floor) in [(0, 52), (20, 53)] {
            let mut spec = CombatSpec::ironclad_starter(17, NO_ENCOUNTER);
            (spec.act, spec.floor, spec.room, spec.ascension) = (4, floor, SpecRoom::Rest, asc);
            spec.stop = Stop::Never;
            spec.final_act = Some(FinalActKeys::ALL);
            spec.hp = 41;
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(g.error, None);
            assert_eq!((g.act_num, g.floor_num), (4, floor));
            assert_eq!(g.final_act, FinalActKeys::ALL.to_final_act());
            assert_eq!(g.room.class, RoomClass::RestRoom);
            assert_eq!(g.curr_map_node, ACT4_REST_NODE);
            assert!(g.first_room_chosen);
            assert_eq!((g.path_x.clone(), g.path_y.clone()), (vec![3], vec![0]));
            assert_eq!(g.monster_list, [EncounterId::ShieldAndSpear; 3]);
            assert_eq!(g.boss_list, [EncounterId::TheHeart; 3]);
            assert_eq!(g.rng.map, StsRandom::new(17 + 1200));
            assert_eq!((g.map.height(), g.map.width()), (5, 7));
            assert_eq!(g.chances, LevelChances::for_act(4, asc));
            assert_eq!((g.player.c.hp, g.player.c.max_hp), (41, 80));
            assert_eq!(g.player.master_deck.len(), 10);
            let built = act_start_run(&spec, None);
            assert_eq!(built.act_num, 4);
            assert_eq!(built.map, g.map);
        }
    }

    /// `survival` (protocol.md §4.5; M5, test-only): written only when set (every other spec is
    /// the same bytes), a bool or a `bad_request`, accepted with any `stop`; step 4 gives the
    /// player SURVIVAL_HP of max HP and HP in place of the spec's, and the game is a survival
    /// episode (`auto_win` legal at its COMBAT_TURN decisions).
    #[test]
    fn a_survival_spec_starts_at_survival_hp() {
        use crate::game::SURVIVAL_HP;
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::JawWorm);
        assert!(spec.to_json().get("survival").is_none());
        spec.survival = true;
        let v = spec.to_json();
        assert_eq!(v.get("survival"), Some(&Value::Bool(true)));
        assert_eq!(CombatSpec::from_json(&v).unwrap(), spec);
        let Value::Obj(mut m) = v else { unreachable!() };
        m.insert("survival".into(), Value::Int(1));
        assert!(matches!(
            CombatSpec::from_json(&Value::Obj(m)),
            Err(SpecError::BadRequest(_))
        ));
        assert_eq!(spec.validate(), Ok(()));
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            (g.player.c.max_hp, g.player.c.hp),
            (SURVIVAL_HP, SURVIVAL_HP)
        );
        assert!(g.cfg.survival);
        spec.survival = false;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!((g.player.c.max_hp, g.player.c.hp), (80, 80));
        assert!(!g.cfg.survival);
    }

    /// A survival act start at Acts 2 and 3 (M5; tracks V and D): the run built through
    /// TheCity or TheBeyond without play (whose transitions heal by the ascension rule), then the
    /// SetupOp, whose step 4 gives SURVIVAL_HP of max HP and HP in place of the spec's, as the
    /// oracle's `Scenario.setUp` does; under `act_end` and `none`, at an Act-2 elite node and the
    /// Act-3 boss, at A0 and A20.
    #[test]
    fn a_survival_act_start_at_acts_2_and_3_has_survival_hp() {
        use crate::game::SURVIVAL_HP;
        use crate::rooms::RoomClass;
        let mut city = crate::dungeons::new_run(41, 0, None);
        crate::dungeons::build_acts_through(&mut city, 2);
        let (x, y) = city
            .map
            .rows()
            .iter()
            .flatten()
            .find(|n| n.has_edges() && n.room == Some(RoomClass::MonsterRoomElite))
            .map(|n| (n.x, n.y))
            .expect("an elite node on TheCity's map");
        for stop in [Stop::ActEnd, Stop::Never] {
            for ascension in [0, 20] {
                let mut elite = CombatSpec::ironclad_starter(41, EncounterId::BookOfStabbing);
                elite.act = 2;
                elite.floor = first_floor(2) + y;
                elite.room = SpecRoom::Elite;
                elite.node = Some((x, y));
                let mut boss = CombatSpec::ironclad_starter(43, EncounterId::Hexaghost);
                boss.act = 3;
                boss.floor = boss_floor(3);
                boss.room = SpecRoom::Boss;
                for mut spec in [elite, boss] {
                    spec.stop = stop;
                    spec.ascension = ascension;
                    spec.survival = true;
                    let g = start_combat(&spec, TraceOpts::NONE).unwrap();
                    assert_eq!(g.act_num, spec.act);
                    assert_eq!(
                        (g.player.c.max_hp, g.player.c.hp),
                        (SURVIVAL_HP, SURVIVAL_HP),
                        "act {} {stop:?} A{ascension}",
                        spec.act
                    );
                    assert!(g.cfg.survival);
                    spec.survival = false;
                    let g = start_combat(&spec, TraceOpts::NONE).unwrap();
                    assert_eq!((g.player.c.max_hp, g.player.c.hp), (80, 80));
                }
            }
        }
    }

    /// A bottled relic's `card` (protocol.md §4.5): the JSON round trip (written only when
    /// set), the refusals the oracle shares (a relic that holds no card, an index off the deck,
    /// two bottles on one card), and the save loader's effect (J:core/CardCrawlGame.java:992-1043):
    /// the deck card's flag, the relic's `card` the deck card itself, and the bottled card on top
    /// of the draw pile at the combat's start, so in the opening hand
    /// (J:cards/CardGroup.java:980-1009, `initializeDeck`).
    #[test]
    fn a_bottled_relic_holds_a_deck_card() {
        use crate::canonical::fields::DeckCard;
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::JawWorm);
        let bottle = |id: RelicId, card: Option<i32>| RelicEntry {
            id,
            counter: None,
            used_up: None,
            grayscale: None,
            card,
        };
        // An empty bottle: written without the key, as before the field existed.
        spec.relics.push(bottle(RelicId::BottledLightning, None));
        let v = spec.to_json();
        assert!(
            v.get("relics").unwrap().as_array().unwrap()[1]
                .get("card")
                .is_none()
        );
        spec.relics[1].card = Some(5);
        spec.relics.push(bottle(RelicId::BottledFlame, Some(9)));
        let v = spec.to_json();
        assert_eq!(
            v.get("relics").unwrap().as_array().unwrap()[2].get("card"),
            Some(&Value::Int(9))
        );
        assert_eq!(CombatSpec::from_json(&v).unwrap(), spec);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let deck = &g.player.master_deck;
        assert!(deck[5].in_bottle_lightning && !deck[5].in_bottle_flame);
        assert!(deck[9].in_bottle_flame && !deck[9].in_bottle_lightning);
        let flagged = deck
            .iter()
            .filter(|c| c.in_bottle_flame || c.in_bottle_lightning || c.in_bottle_tornado)
            .count();
        assert_eq!(flagged, 2);
        assert_eq!(relics::deck_card(&g, 1), DeckCard::Master(deck[5].uid));
        assert_eq!(relics::deck_card(&g, 2), DeckCard::Master(deck[9].uid));
        // Settled to the first turn: both bottled cards (their combat copies share the master
        // cards' `uuid`) were drawn first.
        let bottled = [deck[5].uuid, deck[9].uuid];
        let mut g = g;
        crate::settle::run_until_decision(&mut g);
        let hand: Vec<u32> = g.player.hand.iter().map(|&c| g.cards[c].uuid).collect();
        assert!(
            bottled.iter().all(|u| hand.contains(u)),
            "{hand:?} {bottled:?}"
        );
        // The refusals.
        let bad = |s: &CombatSpec| matches!(s.validate(), Err(SpecError::BadRequest(_)));
        let mut s = spec.clone();
        s.relics[0].card = Some(0);
        assert!(bad(&s), "Burning Blood holds no card");
        for k in [-1, 10, i32::MAX] {
            let mut s = spec.clone();
            s.relics[2].card = Some(k);
            assert!(bad(&s), "card {k}");
        }
        let mut s = spec.clone();
        s.relics[2].card = Some(5);
        assert!(bad(&s), "two bottles on one card");
        let Value::Obj(mut m) = spec.to_json() else {
            unreachable!()
        };
        let Some(Value::Arr(rs)) = m.get_mut("relics") else {
            unreachable!()
        };
        rs[2] = Value::obj([
            ("id", Value::str("Bottled Flame")),
            ("card", Value::str("9")),
        ]);
        assert!(matches!(
            CombatSpec::from_json(&Value::Obj(m)),
            Err(SpecError::BadRequest(_))
        ));
    }

    #[test]
    fn each_room_reads_its_own_list() {
        for (room, class, elite_trigger) in [
            (SpecRoom::Monster, RoomClass::MonsterRoom, false),
            (SpecRoom::Elite, RoomClass::MonsterRoomElite, true),
            (SpecRoom::Boss, RoomClass::MonsterRoomBoss, false),
        ] {
            let mut spec = CombatSpec::ironclad_starter(11, EncounterId::JawWorm);
            spec.room = room;
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(g.room.class, class);
            assert_eq!(g.room.elite_trigger, elite_trigger);
            assert!(g.room.combat_start_pending);
            assert_eq!(g.last_combat_metric_key, Some(EncounterId::JawWorm));
            let jaw = crate::generated::ids::MonsterId::JawWorm;
            assert!(g.mons.list.len() == 1 && g.mons.list[0].id == jaw);
            // The run's lists (the dungeon constructor's), the key at the head of the room's own
            // list only (the room is left by `nextRoomTransition`, which pops it); a boss room
            // removed its bossList head.
            let run = Game::new_run(spec.seed, 0, None);
            let want = |r: SpecRoom, l: &[EncounterId]| {
                let mut v = l.to_vec();
                if r == room && r != SpecRoom::Boss {
                    v.insert(0, EncounterId::JawWorm);
                }
                v
            };
            assert_eq!(g.monster_list, want(SpecRoom::Monster, &run.monster_list));
            assert_eq!(
                g.elite_monster_list,
                want(SpecRoom::Elite, &run.elite_monster_list)
            );
            assert_eq!(g.boss_list, run.boss_list);
            let boss_key = if room == SpecRoom::Boss {
                Some(EncounterId::JawWorm)
            } else {
                run.boss_key
            };
            assert_eq!(g.boss_key, boss_key);
        }
    }

    /// `stop` and `node` (protocol.md §4.5, M3): the JSON round trip, the validation rules the
    /// oracle's Scenario shares, and the act start's map fields (`firstRoomChosen`, the node,
    /// the path entry; J:map/MapRoomNode.java:182-203, DungeonMap.java:64-86) against the
    /// combat start's inert node `(0, floor - 1)` / `(-1, 15)`.
    #[test]
    fn stop_and_node_are_validated_and_enter_the_node() {
        let base = CombatSpec::ironclad_starter(11, EncounterId::JawWorm);
        // combat_end: the default, written as before; the inert step-6 node.
        let v = base.to_json();
        assert_eq!(v.get("stop"), Some(&Value::str("combat_end")));
        assert!(v.get("node").is_none());
        assert_eq!(CombatSpec::from_json(&v).unwrap(), base);
        let g = start_combat(&base, TraceOpts::NONE).unwrap();
        assert_eq!(g.cfg.stop, Stop::CombatEnd);
        assert!(!g.first_room_chosen);
        assert_eq!(g.curr_map_node, (0, 0));
        assert!(g.path_x.is_empty() && g.path_y.is_empty() && g.next_room.is_none());
        // act_end at a node.
        let mut act = base.clone();
        act.floor = 4;
        act.stop = Stop::ActEnd;
        act.node = Some((5, 3));
        let v = act.to_json();
        assert_eq!(v.get("stop"), Some(&Value::str("act_end")));
        assert_eq!(
            v.get("node"),
            Some(&Value::obj([("x", Value::Int(5)), ("y", Value::Int(3))]))
        );
        assert_eq!(CombatSpec::from_json(&v).unwrap(), act);
        // The act start's map fields, on a fresh game (the dungeon constructor is track A's;
        // `start_combat` builds it first, and refuses the act start while it is the stub).
        let g = setup_and_enter(Game::new(act.seed), &act, None, TraceOpts::NONE);
        assert_eq!(g.cfg.stop, Stop::ActEnd);
        assert!(g.first_room_chosen);
        assert_eq!(g.curr_map_node, (5, 3));
        assert_eq!((g.path_x.clone(), g.path_y.clone()), (vec![5], vec![3]));
        assert_eq!(g.floor_num, 4);
        // A boss act start: the map's boss node and the boss click's path entry.
        let mut boss = base.clone();
        boss.room = SpecRoom::Boss;
        boss.floor = BOSS_FLOOR;
        boss.stop = Stop::ActEnd;
        let g = setup_and_enter(Game::new(boss.seed), &boss, None, TraceOpts::NONE);
        assert_eq!(g.curr_map_node, BOSS_NODE);
        assert_eq!((g.path_x.clone(), g.path_y.clone()), (vec![1], vec![15]));
        assert!(g.first_room_chosen);
        let g = start_combat(
            &CombatSpec {
                stop: Stop::CombatEnd,
                ..boss.clone()
            },
            TraceOpts::NONE,
        )
        .unwrap();
        assert_eq!(g.curr_map_node, BOSS_NODE);
        assert!(g.path_x.is_empty() && !g.first_room_chosen);
        // A boss room before BOSS_FLOOR keeps the inert `(0, floor - 1)`, as the oracle's
        // `Scenario.enter` builds it (protocol.md §4.5 step 6).
        let g = start_combat(
            &CombatSpec {
                stop: Stop::CombatEnd,
                floor: 15,
                ..boss.clone()
            },
            TraceOpts::NONE,
        )
        .unwrap();
        assert_eq!(g.curr_map_node, (0, 14));
        // An act start's boss enters the boss node on any floor (its path entry is the boss
        // click's).
        let early = CombatSpec {
            floor: 15,
            ..boss.clone()
        };
        let g = setup_and_enter(Game::new(early.seed), &early, None, TraceOpts::NONE);
        assert_eq!(g.curr_map_node, BOSS_NODE);
        // The refusals, as the oracle's Scenario refuses them.
        let bad = |s: CombatSpec| matches!(s.validate(), Err(SpecError::BadRequest(_)));
        assert!(bad(CombatSpec {
            node: Some((0, 0)),
            ..base.clone()
        }));
        assert!(bad(CombatSpec {
            stop: Stop::ActEnd,
            ..base.clone()
        }));
        assert!(bad(CombatSpec {
            node: Some((7, 3)),
            ..act.clone()
        }));
        assert!(bad(CombatSpec {
            node: Some((-1, 3)),
            ..act.clone()
        }));
        assert!(bad(CombatSpec {
            node: Some((2, 2)),
            ..act.clone()
        }));
        assert!(bad(CombatSpec {
            node: Some((1, 15)),
            ..boss.clone()
        }));
        // `none` (M5) starts an act like `act_end`: a hallway spec needs its node.
        assert!(bad(CombatSpec {
            stop: Stop::Never,
            ..base.clone()
        }));
        assert_eq!(
            CombatSpec {
                stop: Stop::Never,
                ..act.clone()
            }
            .validate(),
            Ok(())
        );
        // JSON: an unknown stop, a malformed node.
        let with = |k: &str, v: Value| {
            let mut m = act.to_json().as_object().unwrap().clone();
            m.insert(k.to_string(), v);
            Value::Obj(m)
        };
        for j in [
            with("stop", Value::str("later")),
            with("node", Value::obj([("x", Value::Int(1))])),
            with(
                "node",
                Value::obj([
                    ("x", Value::Int(1)),
                    ("y", Value::Int(3)),
                    ("z", Value::Int(0)),
                ]),
            ),
        ] {
            assert!(matches!(
                CombatSpec::from_json(&j),
                Err(SpecError::BadRequest(_))
            ));
        }
    }
}
