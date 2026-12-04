//! Java: com/megacrit/cardcrawl/dungeons/ — the acts ([`exordium`], [`the_city`],
//! [`the_beyond`], and [`the_ending`]: Act 4, behind the final act) and `AbstractDungeon`'s behaviour
//! ([`abstract_dungeon`]), plus the run start that builds the first act ([`new_run`]: the game's
//! own path from the character select, which the oracle's `Runs.java` follows step by step) and
//! the act transition that builds the next ([`next_dungeon`]: `CardCrawlGame.update`'s
//! next-dungeon path, J:core/CardCrawlGame.java:691-720, 1150-1164).

pub mod abstract_dungeon;
pub mod exordium;
pub mod the_beyond;
pub mod the_city;
pub mod the_ending;

use crate::characters::abstract_player;
use crate::content::ContentMask;
use crate::game::{FinalAct, Game};
use crate::generated::enums::PlayerClass;
use crate::generated::ids::RelicId;
use crate::generated::relics::RelicLibrary;
use crate::screens::dungeon_map_screen;
use crate::trace::TraceOpts;

/// The act dungeons `CardCrawlGame.getDungeon(key, p)` builds (J:core/CardCrawlGame.java:
/// 1150-1164): `TheEnding` (Act 4) only behind the run's final act (`Settings.isFinalActAvailable`
/// and the three keys: SpireHeart's door, [`next_dungeon`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DungeonId {
    Exordium,
    TheCity,
    TheBeyond,
    TheEnding,
}

impl DungeonId {
    /// `AbstractDungeon.id` (the class's `ID`).
    pub const fn id(self) -> &'static str {
        match self {
            DungeonId::Exordium => exordium::ID,
            DungeonId::TheCity => the_city::ID,
            DungeonId::TheBeyond => the_beyond::ID,
            DungeonId::TheEnding => the_ending::ID,
        }
    }

    /// `AbstractDungeon.actNum` once its constructor's `dungeonTransitionSetup` has run.
    pub const fn act(self) -> i32 {
        match self {
            DungeonId::Exordium => 1,
            DungeonId::TheCity => 2,
            DungeonId::TheBeyond => 3,
            DungeonId::TheEnding => 4,
        }
    }

    /// The dungeon of act `act` (1-4), else `None`.
    pub const fn of_act(act: i32) -> Option<DungeonId> {
        match act {
            1 => Some(DungeonId::Exordium),
            2 => Some(DungeonId::TheCity),
            3 => Some(DungeonId::TheBeyond),
            4 => Some(DungeonId::TheEnding),
            _ => None,
        }
    }

    /// `TreasureRoomBoss.getNextDungeonName()` (J:rooms/TreasureRoomBoss.java:36-51), which its
    /// constructor stores in `CardCrawlGame.nextDungeon`: Exordium → TheCity → TheBeyond, and
    /// none after TheBeyond outside Endless (the Act-3 boss room never leads to a boss chest:
    /// J:ui/buttons/ProceedButton.java:101-112; SpireHeart's door names TheEnding itself,
    /// [`next_dungeon`]), nor after TheEnding.
    pub const fn next(self) -> Option<DungeonId> {
        match self {
            DungeonId::Exordium => Some(DungeonId::TheCity),
            DungeonId::TheCity => Some(DungeonId::TheBeyond),
            DungeonId::TheBeyond | DungeonId::TheEnding => None,
        }
    }

    /// The act's constructor, `new X(p, specialOneTimeEventList)` (J:core/CardCrawlGame.java:
    /// 1150-1164): [`abstract_dungeon::construct`] and the subclass's own body.
    pub fn construct(self, g: &mut Game) {
        match self {
            DungeonId::Exordium => exordium::construct(g),
            DungeonId::TheCity => the_city::construct(g),
            DungeonId::TheBeyond => the_beyond::construct(g),
            DungeonId::TheEnding => the_ending::construct(g),
        }
    }

    /// The subclass's `generateMonsters()`.
    pub(crate) fn generate_monsters(self, g: &mut Game) {
        match self {
            DungeonId::Exordium => exordium::generate_monsters(g),
            DungeonId::TheCity => the_city::generate_monsters(g),
            DungeonId::TheBeyond => the_beyond::generate_monsters(g),
            DungeonId::TheEnding => the_ending::generate_monsters(g),
        }
    }

    /// The subclass's `initializeBoss()`.
    pub(crate) fn initialize_boss(self, g: &mut Game) {
        match self {
            DungeonId::Exordium => exordium::initialize_boss(g),
            DungeonId::TheCity => the_city::initialize_boss(g),
            DungeonId::TheBeyond => the_beyond::initialize_boss(g),
            DungeonId::TheEnding => the_ending::initialize_boss(g),
        }
    }

    /// The subclass's `initializeEventList()`.
    pub(crate) fn initialize_event_list(self, g: &mut Game) {
        match self {
            DungeonId::Exordium => exordium::initialize_event_list(g),
            DungeonId::TheCity => the_city::initialize_event_list(g),
            DungeonId::TheBeyond => the_beyond::initialize_event_list(g),
            DungeonId::TheEnding => the_ending::initialize_event_list(g),
        }
    }

    /// The subclass's `initializeShrineList()`.
    pub(crate) fn initialize_shrine_list(self, g: &mut Game) {
        match self {
            DungeonId::Exordium => exordium::initialize_shrine_list(g),
            DungeonId::TheCity => the_city::initialize_shrine_list(g),
            DungeonId::TheBeyond => the_beyond::initialize_shrine_list(g),
            DungeonId::TheEnding => the_ending::initialize_shrine_list(g),
        }
    }
}

/// A new run (DESIGN §6 item 1; the oracle's `Runs.embark` + `embarkNow`): the Embark handler
/// (J:screens/charSelect/CharacterSelectScreen.java:297-327), the `CHAR_SELECT` branch of
/// `CardCrawlGame.update` (J:core/CardCrawlGame.java:637-690) and `getDungeon("Exordium")`
/// (:697-709, 1166-1177: `new Exordium(p, new ArrayList<>())`). `ascension` is the typed level
/// (`AbstractDungeon.ascensionLevel`, 0-20); `content` the episode's O9 mask (`None`: exact).
pub fn new_run(seed: i64, ascension: i32, content: Option<&ContentMask>) -> Game {
    new_run_traced(seed, ascension, content, TraceOpts::default())
}

/// [`new_run`] with the traces switched on from the Embark glue (traces.md §1): the oracle arms
/// its episode before `Runs.embark`, so the constructor's draws are part of a `new_run`'s first
/// record set (`Episode::run`).
pub fn new_run_traced(
    seed: i64,
    ascension: i32,
    content: Option<&ContentMask>,
    trace: TraceOpts,
) -> Game {
    new_run_opts(seed, ascension, content, trace, false)
}

/// [`new_run_traced`] with the run's content settings: `final_act` is the engine's run setting
/// for the final act (docs/research/2026-10-07-act4-plan.md decision 1; off by default): where
/// the `CHAR_SELECT` branch calls `Settings.setFinalActAvailability()` (J:core/CardCrawlGame.java:
/// 650), `isFinalActAvailable` becomes `final_act` (the oracle sets the profile's three `_WIN`
/// prefs in memory before the same call, `Runs.embark`), so every key hook of Acts 1-3 is live
/// from the first map on (`setEmeraldElite`'s `mapRng` draw, the campfire's Recall, the chests'
/// sapphire key, the burning elite) and a run holding the three keys goes on through SpireHeart's
/// door into TheEnding. Off, the run is [`new_run_traced`]'s, byte for byte.
pub fn new_run_opts(
    seed: i64,
    ascension: i32,
    content: Option<&ContentMask>,
    trace: TraceOpts,
    final_act: bool,
) -> Game {
    let fa = FinalAct {
        available: final_act,
        ..FinalAct::default()
    };
    new_run_final_act(seed, ascension, content, trace, fa)
}

/// [`new_run_opts`] with the keys too (HL-ENG, 2026-10-07; an act start's
/// `CombatSpec::final_act`, protocol.md §4.5): `isFinalActAvailable` and the three keys set at the
/// `CHAR_SELECT` point, after the start-over reset cleared them (J:core/CardCrawlGame.java:453-456,
/// 650; the oracle's `Runs.embark` sets the statics at the same point), so Exordium's map, and
/// every later act's an act start builds, is generated with them: an act built with the emerald
/// held marks no burning elite. `final_act` without `available` is [`new_run_opts`] off.
pub fn new_run_final_act(
    seed: i64,
    ascension: i32,
    content: Option<&ContentMask>,
    trace: TraceOpts,
    final_act: FinalAct,
) -> Game {
    new_run_as(
        PlayerClass::Ironclad,
        seed,
        ascension,
        content,
        trace,
        final_act,
    )
}

/// [`new_run_final_act`] as `class` (the multi-character port's step S4; `new_run`'s and the
/// spec's `character`, protocol.md §4.4-4.5): `CardCrawlGame.chosenCharacter`, which the Embark
/// handler sets from the character select (J:screens/charSelect/CharacterSelectScreen.java:
/// 297-327) and the `CHAR_SELECT` branch hands to `createCharacter` (J:core/CardCrawlGame.java:
/// 652; the oracle's `Runs.embark` with its `character`). The Ironclad's is every run before
/// the parameter existed, byte for byte.
pub fn new_run_as(
    class: PlayerClass,
    seed: i64,
    ascension: i32,
    content: Option<&ContentMask>,
    trace: TraceOpts,
    final_act: FinalAct,
) -> Game {
    debug_assert!(
        final_act.available || final_act == FinalAct::default(),
        "keys without the final act"
    );
    build_run(
        class,
        seed,
        ascension,
        content,
        trace,
        Map::Generate,
        final_act,
    )
}

/// [`new_run`] at level 0 with no mask, without `generateMap` (`exordium::construct_with`): a
/// `combat_end` scenario's run (`spec::start_combat_in`). Canonical format 2 dumps the run's
/// lists and pools but not the map, a combat never reads it (step 6 enters an inert node), and
/// SetupOp step 0 re-seeds `mapRng`, the one stream the map draws on (protocol.md §4.5), so the
/// state at every decision is the full run's; about 12 of the 18 µs and most of the
/// allocations a full `new_run` adds to a combat start.
pub fn new_run_without_map(seed: i64) -> Game {
    new_run_without_map_as(PlayerClass::Ironclad, seed)
}

/// [`new_run_without_map`] as `class`: a `combat_end` scenario's run of the spec's `character`.
pub fn new_run_without_map_as(class: PlayerClass, seed: i64) -> Game {
    build_run(
        class,
        seed,
        0,
        None,
        TraceOpts::default(),
        Map::Skip,
        FinalAct::default(),
    )
}

/// Whether the constructor runs `generateMap` ([`new_run_without_map`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Map {
    Generate,
    Skip,
}

/// The `RelicLibrary` map of a class's own relics (`redRelics`, `greenRelics`, `blueRelics`,
/// `purpleRelics`: J:helpers/RelicLibrary.java:623-650, the class's arm of `populateRelicPool`).
pub const fn class_relic_library(class: PlayerClass) -> RelicLibrary {
    match class {
        PlayerClass::Ironclad => RelicLibrary::Red,
        PlayerClass::TheSilent => RelicLibrary::Green,
        PlayerClass::Defect => RelicLibrary::Blue,
        PlayerClass::Watcher => RelicLibrary::Purple,
    }
}

/// Whether a masked run of `class` lists `r` in `relicsToRemoveOnStart` when its bit is off:
/// every relic but those of another class's library. `RelicLibrary.populateRelicPool(pool, tier,
/// class)` (J:helpers/RelicLibrary.java:615-650) reads the shared map and the class's own, so a
/// relic of another class's map is in none of the five pools and a mask has nothing to remove.
/// The relics of no library map (Circlet, Red Circlet) and the tiers outside the five pools
/// (starter, special) stay in the walk, as before the other classes' relics had ids: the list is
/// part of the canonical state, so for an Ironclad it may not move for any mask. The oracle's
/// twin is `O9.otherClassRelics(class)`.
pub fn run_relic(class: PlayerClass, r: RelicId) -> bool {
    let library = r.def().library;
    matches!(library, RelicLibrary::Shared | RelicLibrary::None)
        || library == class_relic_library(class)
}

fn build_run(
    class: PlayerClass,
    seed: i64,
    ascension: i32,
    content: Option<&ContentMask>,
    trace: TraceOpts,
    map: Map,
    final_act: FinalAct,
) -> Game {
    // startOver's resets (J:core/CardCrawlGame.java:434-487, AbstractDungeon.reset()) are a fresh
    // Game; generateSeeds() is RngBundle::new(seed) (`Game::new`).
    let mut g = Game::new(seed);
    g.trace.reset(trace);
    // AbstractDungeon.reset() (J:dungeons/AbstractDungeon.java:2734-2760): floorNum = 0, actNum
    // = 0 (`Game::new` leaves actNum at 1 for the CombatSpec path, which sets it itself);
    // dungeonTransitionSetup's actNum++ makes Exordium act 1.
    g.act_num = 0;
    g.floor_num = 0;
    g.content_mask = content.cloned();
    // Embark (:310-324): seedSet, isDailyRun = false, ModHelper.setModsFalse (every mod off),
    // generateSeeds(), isAscensionMode = level > 0, ascensionLevel.
    g.ascension_level = ascension;
    // O9 (DESIGN §7.8): the relics the mask turns off join relicsToRemoveOnStart first, in
    // ids.lock order (the oracle adds them in its Embark glue right after generateSeeds,
    // `O9.relicsToRemoveOnStart`; startOver's `AbstractDungeon.reset()` cleared the list);
    // `initializeRelicList` drops them all after the five shuffles, so relicRng does not shift.
    // Prismatic Shard stays in the shop pool under exact content, as in the game (the user,
    // 2026-10-07; O6 retired): its purchase is never legal (`shop_screen::legal`, DESIGN §6 item
    // 8); `ContentMask::implemented()` allows it too, so only a mask that turns it off removes it.
    // The walk leaves out the relics of another class's library ([`run_relic`]): the list of a
    // masked Ironclad run is what it was before those relics had ids, whatever their bits.
    if let Some(m) = content {
        for r in RelicId::ALL {
            if !m.relic(r) && run_relic(class, r) {
                g.relics_to_remove_on_start.push(r);
            }
        }
    }
    // CHAR_SELECT, mainMenuScreen.fadedOut (:645-689): pathX/pathY = new lists;
    // Settings.setFinalActAvailability() (:650; J:core/Settings.java:635-642: the three `_WIN`
    // prefs, which the pinned profile leaves unset, or the run's `final_act` setting, for which
    // the oracle sets them in memory); no trial; createCharacter(chosenCharacter) (:652,
    // 1095-1103): the class's `newInstance()` and markCardAsSeen (profile). startOver cleared the
    // keys (:453-456: the fresh `Game`); an act start holding keys sets them here too
    // ([`new_run_final_act`]).
    g.path_x.clear();
    g.path_y.clear();
    g.final_act = final_act;
    abstract_player::create_character(&mut g, class);
    // :662-665 for each relic: updateDescription (text), onEquip(). None of the four starters
    // overrides `onEquip` (J:relics/BurningBlood.java, SnakeRing.java, CrackedCore.java,
    // PureWater.java: each has its one battle hook, `getUpdatedDescription` and `makeCopy`), so
    // the call is the base class's empty body (J:relics/AbstractRelic.java:507-508) for every
    // class; it is made as Java makes it. :667-671 CardHelper.obtain: metrics (no non-BASIC card
    // in a starter deck anyway).
    for i in 0..g.player.relics.len() {
        crate::relics::on_equip(&mut g, i);
    }
    // :675-688 mode = GAMEPLAY, nextDungeon = "Exordium", the transition screen, the slain
    // counters (metrics).
    // GAMEPLAY (:692-708): getDungeon("Exordium", player) once the transition completes.
    if let Some(m) = content
        && m.act1_closed_for(g.player.class).is_some()
    {
        // DESIGN §7.8 "When a list cannot be filled": the act is closed; reaching its constructor
        // ends the episode as UNIMPLEMENTED (ContentKey::ActLists(1)) instead of looping in
        // populateMonsterList. The oracle refuses the mask before it starts (O9.checkDungeon).
        crate::content_missing(
            &mut g,
            "masked bitset closes act 1 (DESIGN §7.8: UNIMPLEMENTED ActLists)",
        );
        return g;
    }
    exordium::construct_with(&mut g, map);
    // CardCrawlGame.playtime = Profile.playtime(): R-PORTAL's pin, not modelled.
    g
}

/// `CardCrawlGame.update`'s next-dungeon path (J:core/CardCrawlGame.java:691-720): once the
/// fade-out of `ProceedButton.goToNextDungeon` is black the dungeon is dropped
/// (`AbstractDungeon.scene.fadeOutAmbiance()`, a `DungeonTransitionScreen` whose constructor
/// completes it at once: display, `AbstractDungeon.name` and `levelNum` text), and the next
/// frame builds `getDungeon(nextDungeon, player)` (the boss chest's `getNextDungeonName`,
/// [`DungeonId::next`]) and, for any act but Exordium, opens the map with its opening scroll
/// (`dungeonMapScreen.open(true)`: not dismissable, no Return button; `TipTracker.neverShowAgain`
/// is the profile's). The engine runs it at the end of the pass whose fading stage completed the
/// fade ([`abstract_dungeon::pass`]): Java's frames in between update no dungeon.
///
/// A content mask that closes the next act (DESIGN §7.8, `ContentMask::act_closed`) ends the
/// episode UNIMPLEMENTED here, before the constructor rolls a list it could never fill, with the
/// text `masked bitset closes act <n> (DESIGN §7.8: UNIMPLEMENTED ActLists)`; the oracle stops
/// at the same transition with the same text (`O9.closedNextAct`: an `unimplemented` error, the
/// act's problems in its detail).
///
/// Java's `AbstractDungeon.nextRoom` still holds the boss chest's node here (no code nulls it),
/// which `closeCurrentScreen`'s MAP case would read (`!firstRoomChosen && nextRoom != null &&
/// !dismissable` → `firstRoomLogic()`, J:dungeons/AbstractDungeon.java:2504-2511) if anything
/// closed the act's first map before its row-0 click; no input of a MAP decision does
/// (protocol.md §7.3: the node clicks and the potions), so the engine's `next_room`, which it
/// clears after each transition, stays equivalent.
pub fn next_dungeon(g: &mut Game) {
    // `CardCrawlGame.nextDungeon`: the boss chest's `getNextDungeonName()` (the act after this
    // one), or "TheEnding" from SpireHeart's door, whose exit leaves the run in the Act-3
    // VictoryRoom (J:screens/DoorUnlockScreen.java:148-155; only the door beats a dungeon there).
    let door = g.act_num == 3 && g.room.class == crate::rooms::RoomClass::VictoryRoom;
    let next = if door {
        Some(DungeonId::TheEnding)
    } else {
        DungeonId::of_act(g.act_num).and_then(DungeonId::next)
    };
    let Some(next) = next else {
        // No boss chest leads out of TheBeyond outside Endless (its boss room's Proceed goes to
        // the VictoryRoom), and none out of TheEnding (its boss room's Proceed goes to the
        // TrueVictoryRoom): a game that gets here is not one the jar can reach.
        crate::content_missing(
            g,
            "an act transition past TheBeyond or TheEnding (Endless is off)",
        );
        return;
    };
    build_dungeon(g, next);
}

/// The next-dungeon path's build (J:core/CardCrawlGame.java:691-708) of `next`, the dungeon
/// [`next_dungeon`] chose: a closed act stops the episode first (the mask), then
/// `getDungeon(next, p)` and, for any act but Exordium, `dungeonMapScreen.open(true)`.
fn build_dungeon(g: &mut Game, next: DungeonId) {
    if let Some(m) = &g.content_mask
        && m.act_closed_for(next.act(), g.player.class).is_some()
    {
        crate::content_missing(
            g,
            match next {
                DungeonId::TheCity => {
                    "masked bitset closes act 2 (DESIGN §7.8: UNIMPLEMENTED ActLists)"
                }
                DungeonId::TheEnding => {
                    "masked bitset closes act 4 (DESIGN §7.8: UNIMPLEMENTED ActLists)"
                }
                _ => "masked bitset closes act 3 (DESIGN §7.8: UNIMPLEMENTED ActLists)",
            },
        );
        return;
    }
    next.construct(g);
    if g.error.is_some() {
        return;
    }
    if next == DungeonId::TheEnding {
        crate::cov!(g, crate::coverage::Cov::TheEndingEntered);
    }
    if next != DungeonId::Exordium {
        dungeon_map_screen::open(g, true);
    }
}

/// The later acts' dungeons built in order without play, up to act `act` (1-4; 1 does nothing):
/// before each, `floorNum` is set to the floor a played run's transition happens on (the
/// previous act's boss chest, 17 and 34, and the Act-3 VictoryRoom's 51 at A0:
/// `spec::first_floor(next) - 1`), then the next-dungeon path's build ([`next_dungeon`]'s, of
/// the act after the current one: TheCity, TheBeyond, and TheEnding as SpireHeart's door names
/// it, which needs the final act's three keys in a played run; HL-ENG's Act-4 starts hold them).
/// The jar golden's later acts (`cargo xtask golden-dungeon`, the oracle's `dump dungeon` with
/// `act`) and the act starts at Acts 2-4 build them this way on both sides
/// (`Runs.buildActsThrough`). With the floor of a played run the constructors take its paths:
/// `initializeStarterDeck` runs only on floor 0 (J:dungeons/AbstractDungeon.java:271-273); no
/// constructor reads the floor otherwise (TheEnding's at A20, 52 in a played run, alike).
pub fn build_acts_through(g: &mut Game, act: i32) {
    while g.act_num < act && g.error.is_none() {
        let Some(next) = DungeonId::of_act(g.act_num + 1) else {
            crate::content_missing(g, "an act past TheEnding");
            return;
        };
        g.floor_num = crate::spec::first_floor(g.act_num + 1) - 1;
        build_dungeon(g, next);
    }
}

/// `this.generateStrongEnemies(12)` on the current act (J:dungeons/AbstractDungeon.java:1811,
/// 1980): the mid-act refill of `monsterList`, the subclass's override. Unreachable in a played
/// act: the list holds 16 entries in Exordium and 15 later, and it is popped only on leaving a
/// hallway room (at most 13 rows: row 8 is the treasure, row 14 the campfire) or a boss room
/// (twice in Act 3 at A20), so it is never empty when popped or read; Java's
/// `generateExclusions` would throw on the empty list (`content_missing` here).
pub fn generate_strong_enemies(g: &mut Game, count: i32) {
    match g.act_num {
        1 => exordium::generate_strong_enemies(g, count),
        2 => the_city::generate_strong_enemies(g, count),
        3 => the_beyond::generate_strong_enemies(g, count),
        _ => crate::content_missing(g, "generateStrongEnemies outside Acts 1-3"),
    }
}

/// `this.generateElites(10)` on the current act (J:dungeons/AbstractDungeon.java:1804, 1990):
/// the mid-act refill of `eliteMonsterList`, the subclass's override.
pub fn generate_elites(g: &mut Game, count: i32) {
    match g.act_num {
        1 => exordium::generate_elites(g, count),
        2 => the_city::generate_elites(g, count),
        3 => the_beyond::generate_elites(g, count),
        _ => crate::content_missing(g, "generateElites outside Acts 1-3"),
    }
}
