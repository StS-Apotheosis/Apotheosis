//! Java: com/megacrit/cardcrawl/dungeons/AbstractDungeon.java — `update()` as one logical pass
//! (DESIGN §4.3), the room transition (`nextRoomTransitionStart`, `fadeOut`, `updateFading`,
//! `nextRoomTransition()`, `setCurrMapNode`, `generateRoom`, `firstRoomLogic`; DESIGN §6 item 3
//! and R-GATE) and the act's end, the combat rooms' group getters (`getMonsterForRoomCreation`,
//! `getEliteMonsterForRoomCreation`, `getBoss`), the chests' and relics' pools
//! (`getRandomChest`, `returnRandomRelic*`, `returnRandomRelicTier`), the literal screen closing
//! (`closeCurrentScreen`, `openPreviousScreen`, `genericScreenOverlayReset`; DESIGN §4.10),
//! `resetPlayer()`, `onModifyPower()`, the combat card pools' `returnTrulyRandomCardInCombat`
//! and Entropic Brew's `returnRandomPotion`; and the pieces of the constructor an act runs
//! (`dungeonTransitionSetup`, `populateMonsterList`, `populateFirstStrongEnemy`, `setBoss`,
//! `initializePotions`, the `BlightHelper.initialize` mask point, `initializeRelicList`,
//! `initializeSpecialOneTimeEventList`, `generateMap` and `generateRoomTypes`), which
//! [`crate::dungeons::exordium::construct`] calls in Java's order.
//! The reward draws (`getRewardCards`, `rollRarity`, `getCard`) and the statics they read
//! (`cardBlizz*`, the relic pools, the act's chances) are here too (M3 track C).

use crate::actions::game_action_manager;
use crate::cards::{Card, CardRef, abstract_card};
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::dungeons::DungeonId;
use crate::game::{Game, LevelChances, Outcome, RandomPool, RelicPools, Stop};
use crate::generated::enums::CurrentScreen;
use crate::generated::enums::PlayerClass;
use crate::generated::enums::RoomPhase;
use crate::generated::enums::{CardColor, CardRarity, CardTags, CardType, PotionRarity, RelicTier};
use crate::generated::ids::{CardId, EncounterId, EventId, PotionId, RelicId};
use crate::generated::lists::Weighted;
use crate::generated::pools;
use crate::generated::relics::RelicLibrary;
use crate::generated::ui_consts::WIDTH;
use crate::helpers::event_helper::{self, RoomResult};
use crate::helpers::{card_library, monster_helper, potion_helper};
use crate::map::{MAP_HEIGHT, MAP_PATH_DENSITY, MAP_WIDTH, map_generator, room_type_assigner};
use crate::monsters::{abstract_monster, monster_info};
use crate::num::{java_math_round_f32, jround};
use crate::potions::Potion;
use crate::relics::{self, Relic};
use crate::rewards::chests::Chest;
use crate::rng::{JavaUtilRandom, Stream, StsRandom, java_shuffle};
use crate::rooms::{self, Room, RoomClass, abstract_room};
use crate::screens::{
    boss_relic_select_screen, card_reward_screen, combat_reward_screen, death_screen,
    dungeon_map_screen, grid_select_screen, hand_card_select_screen,
};
use crate::settle;
use crate::shop::shop_screen;
use crate::ui::{cancel_button, overlay_menu, proceed_button, top_panel};
use crate::vfx;
use crate::{rng, site};

impl LevelChances {
    /// The values the act's constructor sets (`initializeLevelSpecificChances`): every act shares
    /// all but `cardUpgradedChance`, 0 in Exordium (J:dungeons/Exordium.java:85-99), 0.25 (0.125
    /// from A12) in TheCity (J:dungeons/TheCity.java:63-82), 0.5 (0.25 from A12) in TheBeyond
    /// (J:dungeons/TheBeyond.java:60-79), and TheBeyond's but the chests' and relics' in
    /// TheEnding (J:dungeons/TheEnding.java:140-159; Act 4, behind the final act): any other
    /// `act` gets Exordium's.
    pub fn for_act(act: i32, ascension: i32) -> LevelChances {
        match act {
            2 => crate::dungeons::the_city::level_specific_chances(ascension),
            3 => crate::dungeons::the_beyond::level_specific_chances(ascension),
            4 => crate::dungeons::the_ending::level_specific_chances(ascension),
            _ => crate::dungeons::exordium::level_specific_chances(),
        }
    }
}

impl RelicPools {
    pub fn pool_mut(&mut self, tier: RelicTier) -> &mut Vec<RelicId> {
        match tier {
            RelicTier::Common => &mut self.common,
            RelicTier::Uncommon => &mut self.uncommon,
            RelicTier::Rare => &mut self.rare,
            RelicTier::Shop => &mut self.shop,
            RelicTier::Boss => &mut self.boss,
            RelicTier::Deprecated | RelicTier::Starter | RelicTier::Special => {
                unreachable!("no relic pool for tier {tier:?}")
            }
        }
    }
}

/// `cardBlizzStartOffset`, `cardBlizzGrowth`, `cardBlizzMaxOffset` (:223-226): the rarity pity
/// offset's reset value, step and floor. `cardBlizzRandomizer` itself is
/// `RngBundle::card_blizz_randomizer`.
pub const CARD_BLIZZ_START_OFFSET: i32 = 5;
pub const CARD_BLIZZ_GROWTH: i32 = 1;
pub const CARD_BLIZZ_MAX_OFFSET: i32 = -40;

/// One logical pass ([`pass_stages`]). Not Java: the pass's conservative world marks before and
/// after it (`crate::world::mark_pass`: the room in COMBAT, or holding an event with private
/// pre-rolled state, at either end of the pass).
pub fn pass(g: &mut Game) {
    crate::world::mark_pass(g);
    pass_stages(g);
    crate::world::mark_pass(g);
}

/// One logical pass: the logic stages of `AbstractDungeon.update()` (:2135-2282) in Java
/// order, minus render, sound, input polling and cosmetics. No clock: a pass only orders
/// things.
fn pass_stages(g: &mut Game) {
    // R-DEATH/R-ESCAPE: the release-point test on the state at the pass boundary.
    g.release = settle::release_point(g);
    // :2136-2138 playtime += dt: not modelled; its one logic reader is pinned (R-PORTAL).
    // :2145 topPanel.update(): a potion input is consumed here.
    top_panel::update(g);
    // :2147 updateFading(): a pending fade runs the room transition (R-GATE).
    update_fading(g);
    if g.error.is_some() || g.outcome.is_some() {
        g.passes += 1;
        return;
    }
    // :2148 room.updateObjects(): souls (R-SOUL: none in flight), room potions (events, track D)
    // and the room's spawned relics (their fly-in completes here, R-RELIC).
    abstract_room::update_objects(g);
    // :2157-2238 the screen stage.
    match g.ui.screen {
        CurrentScreen::NoInteract | CurrentScreen::None => {
            // dungeonMapScreen.update() (:2160): nothing is clickable off the MAP screen;
            // scene.update() and eventControllerInput(): display and input.
            dungeon_map_screen::update(g);
            rooms::update(g);
        }
        // :2165-2170 ftue.update(), then room.update(): no tip is ever up (profile).
        CurrentScreen::Ftue => rooms::update(g),
        CurrentScreen::HandSelect => {
            hand_card_select_screen::update(g);
            rooms::update(g);
        }
        // GRID and CARD_REWARD also run room.update() while PeekButton.isPeeking, a UI toggle the
        // engine never sets (V4).
        CurrentScreen::Grid => grid_select_screen::update(g),
        CurrentScreen::CardReward => card_reward_screen::update(g),
        CurrentScreen::CombatReward => combat_reward_screen::update(g),
        CurrentScreen::Map => dungeon_map_screen::update(g),
        // :2207-2210 bossRelicScreen.update(), then room.update().
        CurrentScreen::BossReward => {
            boss_relic_select_screen::update(g);
            rooms::update(g);
        }
        // deathScreen.update(): the return button and stats, display and input.
        CurrentScreen::Death => {}
        // No case: the default only logs.
        CurrentScreen::ChooseOne | CurrentScreen::Transform => {}
        // :2215-2217 shopScreen.update() alone (no room.update()).
        CurrentScreen::Shop => shop_screen::update(g),
        // :2233-2235 doorUnlockScreen.update() alone (SpireHeart's door to Act 4).
        CurrentScreen::DoorUnlock => crate::screens::door_unlock_screen::update(g),
        // :2171-2173 deckViewScreen.update(): scrolling, hover and the card pop-up, display and
        // input (the deck view is up only inside the top panel's deck-button round trip,
        // `top_panel::update`).
        CurrentScreen::MasterDeckView => {}
        CurrentScreen::Settings
        | CurrentScreen::InputSettings
        | CurrentScreen::DiscardView
        | CurrentScreen::ExhaustView
        | CurrentScreen::GameDeckView
        | CurrentScreen::Victory
        | CurrentScreen::Unlock
        | CurrentScreen::Credits
        | CurrentScreen::NeowUnlock => {
            crate::content_missing(g, "AbstractDungeon.update: a screen with no port")
        }
    }
    // :2240-2279 the effects stage: IMMEDIATE effects complete, the queues move.
    vfx::update_lists(g);
    // :2281 overlayMenu.update(): the Proceed and cancel buttons' clicks, then every relic's
    // `update()` (the fly-in of an `obtain()`ed relic completes here, R-RELIC; the polls).
    overlay_menu::update(g);
    // Not Java: a grid selection carried out of its room stops the episode (an unsupported path,
    // docs/DEVIATIONS.md).
    settle::track_grid_pick(g);
    // J:core/CardCrawlGame.java:716-720, after `dungeon.update()`: once the fade-out that
    // `goToNextDungeon` started is black (`isDungeonBeaten && fadeColor.a == 1.0F`: the fading
    // stage above completed it), the game drops the dungeon and shows the transition screen,
    // whose constructor completes it at once; the next frame builds the next act without
    // updating anything else (:691-708). Under `Stop::ActEnd` the fading stage ended the episode
    // instead ([`update_fading`]).
    if g.is_dungeon_beaten && !g.is_fading_out && g.error.is_none() && g.outcome.is_none() {
        crate::dungeons::next_dungeon(g);
    }
    g.passes += 1;
}

/// `nextRoomTransitionStart()` (:1738-1745): `fadeOut()`, `waitingOnFadeOut = true` (never
/// cleared, `notes/design.md`; nothing reads it), `proceedButton.hide()`. The "Terminal" mod is
/// off.
pub fn next_room_transition_start(g: &mut Game) {
    fade_out(g);
    proceed_button::hide(g);
}

/// `fadeOut()` (:2668-2680): `isFadingOut = true` (0.001 s under FAST_MODE: the next pass's
/// fading stage completes it, R-GATE). Java starts it only while `fadeTimer == 0`: no fade-in
/// is modelled (the oracle's Settle waits a room-entry fade-in out before any click), so the
/// guard always holds.
pub fn fade_out(g: &mut Game) {
    g.is_fading_out = true;
}

/// The RNG-trace label of the `?` roll's draw on the `eventRng` duplicate (traces.md §3.3 rule
/// 4; the oracle's `RngTrace` construction-site label).
pub const EVENT_DUP_LABEL: &str = "eventDup@nextRoomTransition";

/// `updateFading()` (:2430-2450): a pending fade-out completes (`isFadingOut = false`) and, unless
/// the dungeon is beaten, runs `nextRoomTransition()`. When it is beaten, `CardCrawlGame.update`
/// builds the next dungeon on seeing the black screen (J:core/CardCrawlGame.java:716-720; the end
/// of [`pass`], `crate::dungeons::next_dungeon`) under `Stop::Never`; any other stop ends the
/// episode here, at the end of the act it started in ([`Outcome::ActEnd`]: a `combat_end`
/// episode never gets this far). The fade-in branch is display.
pub fn update_fading(g: &mut Game) {
    if g.is_fading_out {
        // fadeTimer = 0, fadeColor.a = 1: display
        g.is_fading_out = false;
        if !g.is_dungeon_beaten {
            next_room_transition(g);
        } else if g.cfg.stop != Stop::Never {
            act_end(g);
        }
    }
}

/// The act transition's start: where `getDungeon(nextDungeon)` would run, the end of an
/// `act_end` episode.
fn act_end(g: &mut Game) {
    if g.outcome.is_none() {
        g.outcome = Some(Outcome::ActEnd);
    }
}

/// `resetPlayer()` (:1767-1786).
pub fn reset_player(g: &mut Game) {
    g.player.orbs.clear();
    // anim, health bar: display
    g.player.hand.clear();
    g.player.c.powers.clear();
    // The combat's power objects start here (the arena is per combat).
    g.powers.clear();
    g.player.draw.clear();
    g.know.draw.reset(0); // not Java: crate::know
    g.player.discard.clear();
    g.player.exhaust.clear();
    g.player.limbo.clear();
    crate::creature::lose_block(g, crate::creature::Creature::Player, g.player.c.block, true);
    g.player.damaged_this_combat = 0;
    // :1780-1783: back to a new NeutralStance; `onStanceChange("Neutral")` is empty in the base
    // class (J:characters/AbstractPlayer.java:2772-2773) and animation in the Watcher's.
    if !g.player.stance.is_neutral() {
        g.player.stance = crate::characters::abstract_player::PlayerStance::NEUTRAL;
    }
    g.am.turn = 1;
}

/// `nextRoomTransition(null)` (:1792-1948) into `nextRoom` (`Game::next_room`, its room class
/// `Game::next_room_class`): the reward screen cleared; leaving a combat room pops its list
/// (`eliteMonsterList`, `monsterList`; a regeneration when empty, track A); Note For Yourself's
/// prefs (track D's event; the prefs are not modelled); the screens closed; the effects cleared
/// (an `ObtainKeyEffect` would survive: Act 4); `resetPlayer()`; `floorNum++` (metrics, the
/// ENTER_ROOM save and the tip are not modelled) and the per-floor reseed; the relics'
/// `onEnterRoom`; a stray action queue cleared; the `?` roll (on `new Random(seed,
/// eventRng.counter)`, which then *becomes* `eventRng`) and `generateRoom`; `setCurrMapNode`;
/// the relics' `justEnteredRoom`; `onPlayerEntry`; the player's position; `preBattlePrep` in a
/// monster room. `loadingSave` is false; `path_per_floor` and the render scene are metrics and
/// display.
pub fn next_room_transition(g: &mut Game) {
    // :1793 proceedButton label: display
    // :1794
    combat_reward_screen::clear(g);
    // :1795-1797 nextRoom.room.rewards.clear(): the next room's object is new, its rewards empty.
    // :1799-1820
    match g.room.class {
        RoomClass::MonsterRoomElite => {
            crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world
            if !g.elite_monster_list.is_empty() {
                // logger.info("Removing elite: …")
                g.elite_monster_list.remove(0);
                g.det.elite.note_popped();
            } else {
                crate::dungeons::generate_elites(g, 10);
            }
        }
        RoomClass::MonsterRoom | RoomClass::MonsterRoomBoss => {
            crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world
            if !g.monster_list.is_empty() {
                // logger.info("Removing monster: …")
                g.monster_list.remove(0);
                g.det.monster.note_popped();
            } else {
                crate::dungeons::generate_strong_enemies(g, 12);
            }
        }
        RoomClass::EventRoom => {
            // :1813-1820 `event instanceof NoteForYourself`: the saved card goes to the
            // player prefs (`NOTE_CARD`, `NOTE_UPGRADE`): a profile write, not game state.
        }
        _ => {}
    }
    // :1822-1830 sounds, stance sfx, gridSelectScreen.upgradePreviewCard: display
    // :1831
    g.ui.previous_screen = None;
    // :1832-1833 dynamicBanner.hide(): display; dungeonMapScreen.closeInstantly()
    dungeon_map_screen::close_instantly(g);
    // :1834
    close_current_screen(g);
    // :1835-1837 topPanel hitboxes, fadeIn(), controller values: display
    // :1838-1851 the four effect lists cleared, every topLevelEffect but an ObtainKeyEffect (the
    // decision boundary left no logic effect pending, asserted, so none survives in practice; an
    // effect created done, an Omamori-negated obtain, has no logic left and is cleared as in
    // Java).
    debug_assert!(
        !vfx::live_logic_pending(g),
        "a logic effect is pending at a room transition (DESIGN §4.7)"
    );
    g.fx.list.clear();
    g.fx.top_level
        .retain(|e| matches!(e, vfx::Effect::ObtainKey { .. }));
    g.fx.top_level_queue.clear();
    g.fx.queue.clear();
    // :1852-1853 dungeonMapScreen.dismissable = true; the legend: display
    g.ui.map_screen.dismissable = true;
    reset_player(g);
    // !loadingSave: incrementFloorBasedMetrics, floorNum++, the INTENT_TIP, StatsScreen, the
    // ENTER_ROOM save (metrics, profile and saves are not modelled)
    g.floor_num += 1;
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.reseed_floor(g.seed, g.floor_num);
    // :1869-1870 isLoadingPostCombatSave, isLoadingCompletedEvent: false (no save is loaded)
    // :1871-1875 nextRoom != null && !isLoadingPostCombatSave: onEnterRoom(nextRoom.room)
    if g.next_room.is_some() {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_enter_room(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    if !g.am.actions.is_empty() {
        // logger.info("[WARNING] Line:1904: Action Manager was NOT clear! Clearing")
        game_action_manager::clear(g);
    }
    if let Some(next) = g.next_room {
        // :1883 roomMetricKey = nextRoom.room.getMapSymbol(): metrics
        let mut combat_event = false;
        if g.next_room_class == Some(RoomClass::EventRoom) {
            // :1885-1890 eventRngDuplicate = new Random(seed, eventRng.counter); roll on it;
            // (isLoadingCompletedEvent is false) eventRng = eventRngDuplicate; nextRoom.room =
            // generateRoom(roomResult). The duplicate replays `counter` calls of `random(999)`,
            // so its state is not the live stream's (notes/design.md); drawing on the replaced
            // stream is the same as drawing on the duplicate and then assigning it.
            crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
            // (`event_roll_base`: the seed itself; `eventRng`'s own under the RNG Fix mod, crate::rng::fix.)
            let roll_seed = crate::rng::fix::event_roll_base(g.seed);
            let dup = StsRandom::with_counter(roll_seed, g.rng.event.counter);
            g.rng.event = dup;
            // The draw is recorded under the duplicate's construction-site label (traces.md
            // §3.3 rule 4): Java assigns the duplicate to `eventRng` only after the roll.
            let room_result = event_helper::roll(g, Stream::EventRng, EVENT_DUP_LABEL);
            let class = generate_room(room_result);
            g.next_room_class = Some(class);
            if g.map.get(next.0, next.1).is_some() {
                g.map.node_mut(next.0, next.1).room = Some(class);
            }
            // :1892 roomMetricKey: metrics
            // :1893-1896 a MonsterRoom or MonsterRoomElite from a `?` is a combatEvent.
            combat_event = matches!(class, RoomClass::MonsterRoom | RoomClass::MonsterRoomElite);
            // :1898-1899 setMapSymbol("?"), setMapImg: display
        }
        // :1902-1904 metricData.path_per_floor: metrics
        set_curr_map_node(g, next);
        g.room.combat_event = combat_event;
        g.next_room = None;
        g.next_room_class = None;
    }
    // :1908-1913 getCurrRoom() != null && !isLoadingPostCombatSave: justEnteredRoom
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::just_entered_room(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // :1915-1919 isLoadingCompletedEvent: false. :1920-1926 rich presence: display.
    rooms::on_player_entry(g);
    if g.error.is_some() {
        return;
    }
    // :1929-1934 not Shield and Spear in a MonsterRoom: movePosition(WIDTH * 0.25F, floorY),
    // flipHorizontal = false; Shield and Spear: movePosition(WIDTH / 2.0F, floorY) only.
    if g.room.class.is_monster_room()
        && g.last_combat_metric_key == Some(EncounterId::ShieldAndSpear)
    {
        abstract_player::move_position(g, WIDTH as f32 / 2.0);
    } else {
        abstract_player::move_position(g, WIDTH as f32 * 0.25);
        g.player.c.flip_horizontal = false;
    }
    // :1936-1938 currMapNode.room instanceof MonsterRoom && !isLoadingPostCombatSave
    if g.room.class.is_monster_room() {
        abstract_player::pre_battle_prep(g);
    }
    // :1940-1947 scene.nextRoom, rs: display
}

/// `setCurrMapNode(currMapNode)` (:671-694): the old room disposed (display) together with its
/// monster group (`AbstractRoom.monsters` is the room's; the new room's is null until a
/// `MonsterRoom.onPlayerEntry` builds one: [`crate::monsters::MonsterGroup::leave_room`]),
/// `currMapNode = node`,
/// the new room object (the node's class, built here: the map's rooms carry no state before
/// entry), with the souls group carried over (R-SOUL: none in flight). The "room no longer
/// exists" branch is a save-load repair.
pub fn set_curr_map_node(g: &mut Game, node: (i32, i32)) {
    g.mons.leave_room();
    g.curr_map_node = node;
    let class = g
        .next_room_class
        .expect("setCurrMapNode: the next room's class");
    g.room = Room::new_of(class);
}

/// `generateRoom(roomType)` (:1958-1973): the `?` roll's room class.
pub fn generate_room(room_type: RoomResult) -> RoomClass {
    // logger.info("GENERATING ROOM: …")
    match room_type {
        RoomResult::Elite => RoomClass::MonsterRoomElite,
        RoomResult::Monster => RoomClass::MonsterRoom,
        RoomResult::Shop => RoomClass::ShopRoom,
        RoomResult::Treasure => RoomClass::TreasureRoom,
        RoomResult::Event => RoomClass::EventRoom,
    }
}

/// `firstRoomLogic()` (:611-616): `initializeFirstRoom()` (:1747-1765: `fadeIn()` display,
/// `floorNum++`, and for a MonsterRoom the ENTER_ROOM save or metrics then `floorNum--`;
/// `scene.nextRoom`), then the `left/center/rightRoomAvailable` statics (read by nothing in
/// scope). Reached from `closeCurrentScreen`'s MAP case only while `!firstRoomChosen && nextRoom
/// != null && !dungeonMapScreen.dismissable`, which a click never leaves (the first-row click
/// sets both flags).
fn first_room_logic(g: &mut Game) {
    // initializeFirstRoom(): fadeIn() (display); floorNum++; a MonsterRoom saves or sends
    // metrics (not modelled) and undoes the increment.
    g.floor_num += 1;
    if g.room.class.is_monster_room() {
        g.floor_num -= 1;
    }
    // scene.nextRoom; leftRoomAvailable, centerRoomAvailable, rightRoomAvailable: display
}

/// `getRandomChest()` (:499-506): one `treasureRng.random(0, 99)` against the small and medium
/// chest chances, then the chest's constructor (its own pre-roll).
pub fn get_random_chest(g: &mut Game) -> Chest {
    let roll = rng!(
        g,
        TreasureRng.random_range(0, 99),
        site!("AbstractDungeon#getRandomChest")
    );
    if roll < g.chances.small_chest {
        Chest::small(g)
    } else if roll < g.chances.medium_chest + g.chances.small_chest {
        Chest::medium(g)
    } else {
        Chest::large(g)
    }
}

/// `getMonsterForRoomCreation()` (:1978-1986): an empty `monsterList` is refilled by the act's
/// `generateStrongEnemies(12)` (which stops the episode: Java's `generateExclusions` throws on
/// the empty list, [`crate::dungeons::exordium::generate_exclusions`]); then the head of the list
/// is the encounter (`lastCombatMetricKey`, then `MonsterHelper.getEncounter`).
pub fn get_monster_for_room_creation(g: &mut Game) {
    crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world (the head read)
    if g.monster_list.is_empty() {
        crate::dungeons::generate_strong_enemies(g, 12);
    }
    let Some(&key) = g.monster_list.first() else {
        // The refill stopped the episode (`g.error`); an empty group stands in for Java's throw.
        g.mons.begin_group(0);
        return;
    };
    g.det.monster.note_taken(key);
    // logger.info: logging
    g.last_combat_metric_key = Some(key);
    monster_helper::get_encounter(g, key);
}

/// `getEliteMonsterForRoomCreation()` (:1988-1996): an empty `eliteMonsterList` is refilled by
/// the act's `generateElites(10)`; then its head.
pub fn get_elite_monster_for_room_creation(g: &mut Game) {
    crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world (the head read)
    if g.elite_monster_list.is_empty() {
        crate::dungeons::generate_elites(g, 10);
    }
    let Some(&key) = g.elite_monster_list.first() else {
        g.mons.begin_group(0);
        return;
    };
    g.det.elite.note_taken(key);
    // logger.info: logging
    g.last_combat_metric_key = Some(key);
    monster_helper::get_encounter(g, key);
}

// ---------------------------------------------------------------- the constructor's pieces

/// `AbstractDungeon(name, levelId, p, newSpecialOneTimeEventList)` (:244-290): the part of every
/// act's constructor that runs first, through `super(…)` (`Exordium(p, emptyList)`,
/// `TheCity(p, list)`, `TheBeyond(p, list)`; [`DungeonId::construct`]), with the subclass's
/// overrides (`generateMonsters`, `initializeBoss`, `initializeEventList`,
/// `initializeShrineList`) dispatched on `d`. The player exists. Stops after `generateMonsters`
/// when it set `g.error` (an `"ERROR"` roll under a mask; DESIGN §7.8), as the subclass
/// constructors then do.
pub fn construct(g: &mut Game, d: DungeonId) {
    // :245-251 ascensionCheck (profile), CardCrawlGame.dungeon = this, the timer, name, id (the
    // engine's act number is the dungeon's id: `d.act()` after dungeonTransitionSetup's
    // `actNum++`), player, topPanel.setPlayerName (display).
    // :252 actionManager = new GameActionManager(): the instance fields start afresh, the statics
    // stay (fresh at run start; at an act transition the previous act's last combat's state
    // goes, J:actions/GameActionManager.java:41-67).
    game_action_manager::new_instance(g);
    // :253 overlayMenu = new OverlayMenu(p): new end-turn, Proceed and cancel buttons
    // (J:core/OverlayMenu.java:25-39); a new ProceedButton is hidden with `callingBellCheck` set
    // (J:ui/buttons/ProceedButton.java:62-69), so Calling Bell's tip comes once per act.
    overlay_menu::new_overlay_menu(g);
    // :254-255 dynamicBanner (display), unlocks.clear() (profile).
    // :256 specialOneTimeEventList = newSpecialOneTimeEventList: Exordium's is a new empty list
    // (J:core/CardCrawlGame.java:1153-1154), the later acts' the static list itself (:1156-1158),
    // which the assignment leaves as it is.
    if d == DungeonId::Exordium {
        g.special_one_time_event_list.clear();
    }
    // :257-262 isFadingIn, isFadingOut, waitingOnFadeOut, fadeTimer (display and the fade gate),
    // isDungeonBeaten = false, isScreenUp = false.
    g.is_fading_out = false;
    g.is_dungeon_beaten = false;
    g.ui.is_screen_up = false;
    dungeon_transition_setup(g);
    d.generate_monsters(g);
    if g.error.is_some() {
        return;
    }
    d.initialize_boss(g);
    crate::world::mark(g, crate::world::WorldRead::BossList); // not Java: crate::world (the head read)
    let head = g.boss_list[0];
    set_boss(g, head);
    d.initialize_event_list(g);
    // :268 initializeEventImg(): display
    d.initialize_shrine_list(g);
    // :270 initializeCardPools(): the generated orders (`card_pool` reads them under the mask);
    // every act rebuilds them from scratch, so nothing carries over: the colorless pool's
    // shuffled order (`returnColorlessCard`) goes back to the built one.
    g.colorless_order = ColorlessOrder::default();
    if g.floor_num == 0 {
        abstract_player::initialize_starter_deck(g);
    }
    initialize_potions(g);
    blight_helper_initialize(g);
    // :277-283 id == "Exordium": screen NONE, isScreenUp false; else MAP, isScreenUp true.
    if d == DungeonId::Exordium {
        g.ui.screen = CurrentScreen::None;
        g.ui.is_screen_up = false;
    } else {
        g.ui.screen = CurrentScreen::Map;
        g.ui.is_screen_up = true;
    }
    // :286 "Content generation time": logging
}

/// `dungeonTransitionSetup()` (:2683-2732): `actNum++`, the `cardRng` counter snaps, the path
/// and list resets, `blizzardPotionMod = 0`, the heal, and on floor 0-1 of Exordium the
/// ascension's run-start effects (A14 max HP, A6 HP, A10 Ascender's Bane). `topPanel`, the
/// heal effect, `playtime = 0` (R-PORTAL's pin) and `dungeonMapScreen.map.atBoss` (display)
/// are not modelled.
pub fn dungeon_transition_setup(g: &mut Game) {
    g.act_num += 1;
    let c = g.rng.card.counter;
    if c > 0 && c < 250 {
        rng!(
            g,
            CardRng.set_counter(250),
            site!("AbstractDungeon#dungeonTransitionSetup")
        );
    } else if c > 250 && c < 500 {
        rng!(
            g,
            CardRng.set_counter(500),
            site!("AbstractDungeon#dungeonTransitionSetup")
        );
    } else if c > 500 && c < 750 {
        rng!(
            g,
            CardRng.set_counter(750),
            site!("AbstractDungeon#dungeonTransitionSetup")
        );
    }
    // logger.info("CardRng Counter"), topPanel.unhoverHitboxes(): logging, display
    g.path_x.clear();
    g.path_y.clear();
    g.event_chances.reset_probabilities(); // EventHelper.resetProbabilities()
    g.event_list.clear();
    g.shrine_list.clear();
    // Not Java: crate::world (the lists end with their act, read or not).
    crate::world::mark(g, crate::world::WorldRead::EncounterList);
    crate::world::mark(g, crate::world::WorldRead::BossList);
    g.monster_list.clear();
    g.elite_monster_list.clear();
    g.boss_list.clear();
    // Not Java: the lists' determinizer records start afresh with them.
    g.det.monster = crate::game::ListRecord::default();
    g.det.elite = crate::game::ListRecord::default();
    g.det.boss = crate::game::BossRecord::default();
    g.rng.blizzard_potion_mod = 0;
    // Not Java: a hidden potion roll's record ends with the mod it moved (`crate::know`). The
    // hidden card rarities' (`know.card_roll`) stays, as `cardBlizzRandomizer` does.
    g.know.potion_roll = None;
    if g.ascension_level >= 5 {
        // MathUtils.round((maxHealth - currentHealth) * 0.75F): isub, i2f, fmul, round(F)
        let amt = jround((g.player.c.max_hp - g.player.c.hp) as f32 * 0.75);
        creature::heal(g, Creature::Player, amt, false);
    } else {
        let max = g.player.c.max_hp;
        creature::heal(g, Creature::Player, max, false);
    }
    // floorNum > 1: topPanel.panelHealEffect(): display
    if g.floor_num <= 1 && g.act_num == 1 {
        // CardCrawlGame.dungeon instanceof Exordium: the act being built is Exordium.
        if g.ascension_level >= 14 {
            // player.getAscensionMaxHPLoss() (:2716): the Ironclad's 5
            // (J:characters/Ironclad.java:165-167), 4 for the other three (TheSilent.java:168-170,
            // Defect.java:165-167, Watcher.java:204-206); the generated character table.
            let loss = g.player.class.def().ascension_max_hp_loss;
            creature::decrease_max_health(g, Creature::Player, loss);
        }
        if g.ascension_level >= 6 {
            // MathUtils.round(maxHealth * 0.9F): i2f, fmul, round(F)
            g.player.c.hp = jround(g.player.c.max_hp as f32 * 0.9);
        }
        if g.ascension_level >= 10 {
            // masterDeck.addToTop(new AscendersBane()); markCardAsSeen: profile
            let c = abstract_card::make_copy(CardId::AscendersBane, &mut g.ids);
            g.player.master_deck.push(c);
        }
        // CardCrawlGame.playtime = 0.0F: R-PORTAL pins it.
    }
    // :2731 dungeonMapScreen.map.atBoss = false: the map screen's `DungeonMap` outlives the act
    // in Java; the engine keeps the flag on the act's map, which `generateMap` replaces next.
    g.map.at_boss = false;
}

/// The weighted pool as an act's `generateX` builds and normalises it: the generated raw list
/// (the `new MonsterInfo(key, weight)` lines, `generated::lists`) minus the encounters the O9
/// mask turns off, dropped **before** `MonsterInfo.normalizeWeights` (DESIGN §7.8: the survivors
/// renormalise over the subset; the oracle's `normalizeWeights` shadow does the same), then
/// [`monster_info::normalize_weights`].
pub fn monster_pool(g: &Game, raw: &[Weighted]) -> Vec<Weighted> {
    let mut list = Vec::with_capacity(raw.len());
    monster_pool_into(g, raw, &mut list);
    list
}

/// [`monster_pool`] into `out` (cleared first; no allocation once it has the capacity): the
/// determinizer's list regeneration (`crate::determinize`).
pub fn monster_pool_into(g: &Game, raw: &[Weighted], out: &mut Vec<Weighted>) {
    let mask = g.content_mask.as_ref();
    out.clear();
    out.extend(
        raw.iter()
            .copied()
            .filter(|w| mask.is_none_or(|m| m.encounter(w.encounter))),
    );
    monster_info::normalize_weights(out);
}

/// `MonsterInfo.roll(monsters, monsterRng.random())`: one `monsterRng.random()` and the pick;
/// Java's `"ERROR"` result stops the episode (`None`).
fn roll_encounter(g: &mut Game, monsters: &[Weighted], site: &'static str) -> Option<EncounterId> {
    let roll = crate::draw::random_f(g, crate::rng::Stream::MonsterRng, site);
    let m = monster_info::roll(monsters, roll);
    if m.is_none() {
        crate::content_missing(
            g,
            "MonsterInfo.roll returned \"ERROR\" (the pool's f32 running total fell short of the roll)",
        );
    }
    m
}

/// `populateFirstStrongEnemy(monsters, exclusions)` (:1104-1111): rolls until the pick is outside
/// `exclusions`, then appends it to `monsterList`.
pub fn populate_first_strong_enemy(
    g: &mut Game,
    monsters: &[Weighted],
    exclusions: &[EncounterId],
) {
    crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world
    let mut m;
    loop {
        let Some(x) = roll_encounter(
            g,
            monsters,
            site!("AbstractDungeon#populateFirstStrongEnemy"),
        ) else {
            return;
        };
        m = x;
        if !exclusions.contains(&m) {
            break;
        }
    }
    g.monster_list.push(m);
    g.det.monster.note_generated();
}

/// `populateMonsterList(monsters, numMonsters, elites)` (:1113-1143): `numMonsters` rolls into
/// `eliteMonsterList` (no repeat of the last entry) or `monsterList` (no repeat of the last
/// entry, nor of the one before it once the list has two), a rejected roll not counted (`i--`).
pub fn populate_monster_list(g: &mut Game, monsters: &[Weighted], num_monsters: i32, elites: bool) {
    crate::world::mark(g, crate::world::WorldRead::EncounterList); // not Java: crate::world (the entries before are read)
    let site = site!("AbstractDungeon#populateMonsterList");
    if elites {
        let mut i = 0;
        while i < num_monsters {
            if g.elite_monster_list.is_empty() {
                let Some(m) = roll_encounter(g, monsters, site) else {
                    return;
                };
                g.elite_monster_list.push(m);
                g.det.elite.note_generated();
            } else {
                let Some(to_add) = roll_encounter(g, monsters, site) else {
                    return;
                };
                if to_add != g.elite_monster_list[g.elite_monster_list.len() - 1] {
                    g.elite_monster_list.push(to_add);
                    g.det.elite.note_generated();
                } else {
                    i -= 1;
                }
            }
            i += 1;
        }
    } else {
        let mut i = 0;
        while i < num_monsters {
            if g.monster_list.is_empty() {
                let Some(m) = roll_encounter(g, monsters, site) else {
                    return;
                };
                g.monster_list.push(m);
                g.det.monster.note_generated();
            } else {
                let Some(to_add) = roll_encounter(g, monsters, site) else {
                    return;
                };
                let n = g.monster_list.len();
                if to_add != g.monster_list[n - 1] {
                    if n > 1 && to_add == g.monster_list[n - 2] {
                        i -= 1;
                    } else {
                        g.monster_list.push(to_add);
                        g.det.monster.note_generated();
                    }
                } else {
                    i -= 1;
                }
            }
            i += 1;
        }
    }
}

/// `setBoss(key)` (:328-357): `bossKey = key`; the boss textures are display.
pub fn set_boss(g: &mut Game, key: EncounterId) {
    g.boss_key = Some(key);
}

/// `initializePotions()` (:1186-1188): `PotionHelper.initialize(player.chosenClass)`.
pub fn initialize_potions(g: &mut Game) {
    potion_helper::initialize(g);
}

/// `BlightHelper.initialize()` (:276, 322): the blights are Endless content, so the call itself
/// is nothing here; it is where the O9 mask filters the content the constructor has built so far
/// (DESIGN §7.8): the card pools (read through [`card_pool`] under `Game::content_mask`), the
/// potion pool, the event and shrine lists, and the boss list, whose new head `setBoss` takes
/// again. Order is kept. The oracle hooks the same point.
pub fn blight_helper_initialize(g: &mut Game) {
    let Some(m) = g.content_mask.clone() else {
        return;
    };
    g.potion_pool.retain(|&p| m.potion(p));
    g.event_list.retain(|&e| m.event(e));
    g.shrine_list.retain(|&e| m.event(e));
    crate::world::mark(g, crate::world::WorldRead::BossList); // not Java: crate::world
    g.boss_list.retain(|&e| m.encounter(e));
    match g.boss_list.first() {
        Some(&head) => set_boss(g, head),
        // Refused before the constructor ran (`ContentMask::act1_closed`).
        None => g.boss_key = None,
    }
}

/// `initializeRelicList()` (:1294-1424): the five pools from `RelicLibrary.populateRelicPool`
/// (the generated unshuffled orders), the player's relics joining `relicsToRemoveOnStart` from
/// floor 1 on, the five `Collections.shuffle(pool, new java.util.Random(relicRng.randomLong()))`
/// in order common, uncommon, rare, shop, boss, the mod additions (every mod is off), then every
/// `relicsToRemoveOnStart` entry removed once from each pool (common, uncommon, rare, boss, shop:
/// Java's order). The `Settings.isDebug` listing is logging.
pub fn initialize_relic_list(g: &mut Game) {
    crate::world::mark(g, crate::world::WorldRead::RelicPool); // not Java: crate::world
    // Not Java: the pools' determinizer record starts afresh with them.
    g.det.rejected.clear();
    g.relic_pools.common.clear();
    g.relic_pools.uncommon.clear();
    g.relic_pools.rare.clear();
    g.relic_pools.shop.clear();
    g.relic_pools.boss.clear();
    // RelicLibrary.populateRelicPool(pool, tier, player.chosenClass) (:1300-1304): the shared
    // map then the class's own, by tier (the generated per-class lists; the Ironclad's are the
    // constants every run read before the class was a parameter).
    let class = g.player.class.pools();
    g.relic_pools
        .common
        .extend_from_slice(class.common_relic_pool_unshuffled);
    g.relic_pools
        .uncommon
        .extend_from_slice(class.uncommon_relic_pool_unshuffled);
    g.relic_pools
        .rare
        .extend_from_slice(class.rare_relic_pool_unshuffled);
    g.relic_pools
        .shop
        .extend_from_slice(class.shop_relic_pool_unshuffled);
    g.relic_pools
        .boss
        .extend_from_slice(class.boss_relic_pool_unshuffled);
    if g.floor_num >= 1 {
        for i in 0..g.player.relics.len() {
            let id = g.player.relics[i].id;
            g.relics_to_remove_on_start.push(id);
        }
    }
    let site = site!("AbstractDungeon#initializeRelicList");
    let seed = rng!(g, RelicRng.random_long(), site);
    java_shuffle(&mut g.relic_pools.common, &mut JavaUtilRandom::new(seed));
    let seed = rng!(g, RelicRng.random_long(), site);
    java_shuffle(&mut g.relic_pools.uncommon, &mut JavaUtilRandom::new(seed));
    let seed = rng!(g, RelicRng.random_long(), site);
    java_shuffle(&mut g.relic_pools.rare, &mut JavaUtilRandom::new(seed));
    let seed = rng!(g, RelicRng.random_long(), site);
    java_shuffle(&mut g.relic_pools.shop, &mut JavaUtilRandom::new(seed));
    let seed = rng!(g, RelicRng.random_long(), site);
    java_shuffle(&mut g.relic_pools.boss, &mut JavaUtilRandom::new(seed));
    // :1317-1335 Flight / Uncertain Future (WingedGreaves), Diverse (PrismaticShard),
    // DeadlyEvents (Juzu Bracelet), Hoarder (Smiling Mask), Draft / SealedDeck / Shiny / Insanity
    // (Pandora's Box): every mod is off, so Prismatic Shard stays in the shop pool under exact
    // content, as in the game (its purchase is never legal: `shop_screen::legal`).
    for k in 0..g.relics_to_remove_on_start.len() {
        let remove = g.relics_to_remove_on_start[k];
        let p = &mut g.relic_pools;
        for pool in [
            &mut p.common,
            &mut p.uncommon,
            &mut p.rare,
            &mut p.boss,
            &mut p.shop,
        ] {
            if let Some(i) = pool.iter().position(|&x| x == remove) {
                pool.remove(i);
                // logger.info(derp + " removed."): logging
            }
        }
    }
}

/// The Ironclad's `ASCENSION_LEVEL` pref (`player.getPrefs().getInteger("ASCENSION_LEVEL")`,
/// read by `isNoteForYourselfAvailable`, J:dungeons/AbstractDungeon.java:1473): the pinned
/// profile's `STSDataVagabond` file (J:characters/Ironclad.java:195, the Ironclad's historical
/// pref name) holds `"ASCENSION_LEVEL": "20"` (`data/profile/profile.json`): the reference
/// profile is "fully unlocked", a player who reached A20 (notes/archive/m3.review.md item 24b, B2). So
/// Note For Yourself is in the one-time list at A1-A14 too. No run in scope writes the pref
/// (`CharStat.incrementAscension` runs on the victory and death screens and keeps 20 at 20).
pub const IRONCLAD_PREF_ASCENSION_LEVEL: i32 = 20;

/// What `Prefs.getInteger(key)` answers for a key the file lacks (J:helpers/Prefs.java:24-26).
pub const PREF_INT_ABSENT: i32 = -999;

/// `player.getPrefs().getInteger("ASCENSION_LEVEL")` (J:dungeons/AbstractDungeon.java:1473) under
/// the pinned profile, by class: each class's `loadPrefs` reads its own file
/// ([`crate::generated::characters::CharacterDef::pref_file`]: `STSDataVagabond`,
/// `STSDataTheSilent`, `STSDataDefect`, `STSDataWatcher`). The Ironclad's holds 20
/// ([`IRONCLAD_PREF_ASCENSION_LEVEL`]); the other three files are empty objects in
/// `data/profile/profile.json`, so the key is absent and reads [`PREF_INT_ABSENT`]: for a Silent,
/// a Defect or a Watcher, Note For Yourself is off at A1-A14 on both sides (decided
/// 2026-11-22 with the multi-character port: the profile is not touched; a real fully unlocked
/// profile would hold 20 for each). The test `characters::the_class_prefs_are_the_profiles` reads
/// the file.
pub const fn pref_ascension_level(class: PlayerClass) -> i32 {
    match class {
        PlayerClass::Ironclad => IRONCLAD_PREF_ASCENSION_LEVEL,
        PlayerClass::TheSilent | PlayerClass::Defect | PlayerClass::Watcher => PREF_INT_ABSENT,
    }
}

/// `isNoteForYourselfAvailable()` (:1463-1480): not a daily run; off from A15; on at A0; else
/// on below the character's highest unlocked level ([`pref_ascension_level`]).
pub fn is_note_for_yourself_available(g: &Game) -> bool {
    // Settings.isDailyRun: false
    if g.ascension_level >= 15 {
        false
    } else if g.ascension_level == 0 {
        true
    } else {
        g.ascension_level < pref_ascension_level(g.player.class)
    }
}

/// `initializeSpecialOneTimeEventList()` (:1442-1460).
pub fn initialize_special_one_time_event_list(g: &mut Game) {
    let l = &mut g.special_one_time_event_list;
    l.clear();
    l.push(EventId::AccursedBlacksmith); // "Accursed Blacksmith"
    l.push(EventId::BonfireElementals); // "Bonfire Elementals"
    l.push(EventId::Designer); // "Designer"
    l.push(EventId::Duplicator); // "Duplicator"
    l.push(EventId::FaceTrader); // "FaceTrader"
    l.push(EventId::FountainOfCleansing); // "Fountain of Cleansing"
    l.push(EventId::KnowingSkull); // "Knowing Skull"
    l.push(EventId::Lab); // "Lab"
    l.push(EventId::Nloth); // "N'loth"
    if is_note_for_yourself_available(g) {
        g.special_one_time_event_list.push(EventId::NoteForYourself); // "NoteForYourself"
    }
    let l = &mut g.special_one_time_event_list;
    l.push(EventId::SecretPortal); // "SecretPortal"
    l.push(EventId::TheJoust); // "The Joust"
    l.push(EventId::WeMeetAgain); // "WeMeetAgain"
    l.push(EventId::TheWomanInBlue); // "The Woman in Blue"
}

/// `generateMap()` (:508-542): `MapGenerator.generateDungeon(15, 7, 6, mapRng)`, the count of
/// nodes with edges off row `height - 2`, `generateRoomTypes`, the fixed rows (14 rest, 0
/// monster, 8 treasure; the Endless Mimic branch is off), `distributeRoomsAcrossMap`,
/// `firstRoomChosen = false`, `fadeIn()` (display) and `setEmeraldElite()` (a `mapRng` draw with
/// the final act on, [`set_emerald_elite`]; nothing with it off).
pub fn generate_map(g: &mut Game) {
    let mut m = map_generator::generate_dungeon(g, MAP_HEIGHT, MAP_WIDTH, MAP_PATH_DENSITY);
    let mut count = 0;
    for a in m.rows() {
        for n in a {
            if n.has_edges() && n.y != m.height() - 2 {
                count += 1;
            }
        }
    }
    let mut room_list: Vec<RoomClass> = Vec::new();
    generate_room_types(g, &mut room_list, count);
    let last = m.height() - 1;
    room_type_assigner::assign_row_as_room_type(&mut m, last, RoomClass::RestRoom);
    room_type_assigner::assign_row_as_room_type(&mut m, 0, RoomClass::MonsterRoom);
    room_type_assigner::assign_row_as_room_type(&mut m, 8, RoomClass::TreasureRoom);
    room_type_assigner::distribute_rooms_across_map(g, &mut m, &mut room_list);
    // logger.info(MapGenerator.toString(map, true)), "Game Seed", "Map generation time": logging
    g.map = m;
    g.first_room_chosen = false;
    // fadeIn(): display.
    set_emerald_elite(g);
}

/// `setEmeraldElite()` (:544-561): with the final act available and the emerald key not held,
/// the map's MonsterRoomElite nodes in row then column order (`map.get(i).get(j).room instanceof
/// MonsterRoomElite`: the generator's room objects, so a node on no path has none), and
/// `mapRng.random(0, n - 1)` marks one (`hasEmeraldKey = true`: the burning elite). With no elite
/// node Java's `random(0, -1)` throws (`nextInt(0)`): the episode stops there instead. The log
/// lines are not modelled.
pub fn set_emerald_elite(g: &mut Game) {
    if !(g.final_act.available && !g.final_act.emerald) {
        return;
    }
    let n = g
        .map
        .rows()
        .iter()
        .flatten()
        .filter(|n| n.room == Some(RoomClass::MonsterRoomElite))
        .count() as i32;
    if n == 0 {
        crate::content_missing(
            g,
            "setEmeraldElite on a map with no elite node (Java's mapRng.random(0, -1) throws)",
        );
        return;
    }
    let k = rng!(
        g,
        MapRng.random_range(0, n - 1),
        site!("AbstractDungeon#setEmeraldElite")
    ) as usize;
    let (x, y) = g
        .map
        .rows()
        .iter()
        .flatten()
        .filter(|n| n.room == Some(RoomClass::MonsterRoomElite))
        .map(|n| (n.x, n.y))
        .nth(k)
        .expect("k < n");
    g.map.node_mut(x, y).has_emerald_key = true;
}

/// `generateRoomTypes(roomList, availableRoomCount)` (:561-603): `Math.round(count * chance)`
/// per kind (f32: `i2f; fmul; Math.round(F)`), the elite count times 1.6 from A1 (the "Elite
/// Swarm" mod is off), then the shop, rest, elite and event rooms in that order (treasure rooms
/// have no loop; monster rooms are padded in `distributeRoomsAcrossMap`). The percentages are
/// logging.
fn generate_room_types(g: &Game, room_list: &mut Vec<RoomClass>, available_room_count: i32) {
    let c = g.chances;
    let n = available_room_count as f32;
    let shop_count = java_math_round_f32(n * c.shop_room);
    let rest_count = java_math_round_f32(n * c.rest_room);
    let _treasure_count = java_math_round_f32(n * c.treasure_room);
    let elite_count = if g.ascension_level >= 1 {
        java_math_round_f32(n * c.elite_room * 1.6)
    } else {
        java_math_round_f32(n * c.elite_room)
    };
    let event_count = java_math_round_f32(n * c.event_room);
    // monsterCount: logging only
    for _ in 0..shop_count {
        room_list.push(RoomClass::ShopRoom);
    }
    for _ in 0..rest_count {
        room_list.push(RoomClass::RestRoom);
    }
    for _ in 0..elite_count {
        room_list.push(RoomClass::MonsterRoomElite);
    }
    for _ in 0..event_count {
        room_list.push(RoomClass::EventRoom);
    }
}

/// `getBoss()` (:2129-2133): `dungeonMapScreen.map.atBoss = true`, then `bossKey`'s encounter.
pub fn get_boss(g: &mut Game) {
    g.map.at_boss = true;
    let key: EncounterId = g.boss_key.expect("getBoss: bossKey is null");
    g.last_combat_metric_key = Some(key);
    monster_helper::get_encounter(g, key);
}

/// `closeCurrentScreen()` (:2453-2575), literal (DESIGN §4.10, Decision #38). The per-screen
/// cases keep their logic (`genericScreenOverlayReset`, GRID re-arming COMBAT_REWARD, CARD_REWARD's
/// `onClose` unless `screenSwap`, HAND_SELECT's second `showCombatPanels`, the cancel button's
/// `hide()` where Java calls it: its `hidden` is the legality of `skip` out of combat); banners,
/// sounds, popups and card display state are display. Checked against the jar by
/// `tests/it/screens.rs` (`cargo xtask golden-screens`).
pub fn close_current_screen(g: &mut Game) {
    // :2454 PeekButton.isPeeking = false: a UI toggle the engine never sets.
    if g.ui.previous_screen == Some(g.ui.screen) {
        g.ui.previous_screen = None;
    }
    match g.ui.screen {
        // genericScreenOverlayReset() plus display (banner, sounds, popups, the piles' card
        // display state).
        CurrentScreen::Ftue
        | CurrentScreen::CombatReward
        | CurrentScreen::BossReward
        | CurrentScreen::NeowUnlock => generic_screen_overlay_reset(g),
        // :2464-2493 (the deck views), :2494-2503 (settings): `overlayMenu.cancelButton.hide()`,
        // then the reset (the settings popups are display). `CancelButton.hidden` is the
        // legality of `skip` out of combat, so the hides are logic.
        CurrentScreen::MasterDeckView
        | CurrentScreen::GameDeckView
        | CurrentScreen::DiscardView
        | CurrentScreen::ExhaustView
        | CurrentScreen::Settings
        | CurrentScreen::InputSettings => {
            cancel_button::hide(g);
            generic_screen_overlay_reset(g);
        }
        // :2538-2542 (shop), :2555-2558 (transform): the sound (display), the reset, then
        // `overlayMenu.cancelButton.hide()`.
        CurrentScreen::Shop | CurrentScreen::Transform => {
            generic_screen_overlay_reset(g);
            cancel_button::hide(g);
        }
        // :2504-2511
        CurrentScreen::Map => {
            generic_screen_overlay_reset(g);
            dungeon_map_screen::close(g);
            if !g.first_room_chosen && g.next_room.is_some() && !g.ui.map_screen.dismissable {
                g.first_room_chosen = true;
                first_room_logic(g);
            }
        }
        // :2512-2517
        CurrentScreen::Grid => {
            generic_screen_overlay_reset(g);
            if !g.ui.combat_reward.rewards.is_empty() {
                g.ui.previous_screen = Some(CurrentScreen::CombatReward);
            }
        }
        // :2518-2525: the cancel button hidden (:2519), the banner (display), the reset.
        CurrentScreen::CardReward => {
            cancel_button::hide(g);
            generic_screen_overlay_reset(g);
            if !g.ui.screen_swap {
                card_reward_screen::on_close(g);
            }
        }
        // :2534-2537
        CurrentScreen::HandSelect => {
            generic_screen_overlay_reset(g);
            overlay_menu::show_combat_panels(g);
        }
        // :2543-2550 logger.info("UNSPECIFIED CASE"); NONE, CHOOSE_ONE and NO_INTERACT fall to
        // the default too.
        CurrentScreen::Death
        | CurrentScreen::Victory
        | CurrentScreen::Unlock
        | CurrentScreen::Credits
        | CurrentScreen::DoorUnlock
        | CurrentScreen::None
        | CurrentScreen::ChooseOne
        | CurrentScreen::NoInteract => {}
    }
    // :2561-2574
    match g.ui.previous_screen {
        None => g.ui.screen = CurrentScreen::None,
        Some(_) if g.ui.screen_swap => g.ui.screen_swap = false,
        Some(prev) => {
            g.ui.screen = prev;
            g.ui.previous_screen = None;
            if g.room.reward_time {
                g.ui.previous_screen = Some(CurrentScreen::CombatReward);
            }
            g.ui.is_screen_up = true;
            open_previous_screen(g, prev);
        }
    }
}

/// `openPreviousScreen(s)` (:2577-2638). The reopened screens the engine ports write their state;
/// the settings, map and unlock cases and the default are display; the screens the engine does
/// not have (deck and pile views, victory, Neow unlock) are `content_missing`.
pub fn open_previous_screen(g: &mut Game, s: CurrentScreen) {
    match s {
        CurrentScreen::MasterDeckView
        | CurrentScreen::GameDeckView
        | CurrentScreen::DiscardView
        | CurrentScreen::ExhaustView
        | CurrentScreen::Victory
        | CurrentScreen::NeowUnlock => {
            crate::content_missing(g, "openPreviousScreen: a screen with no port")
        }
        // :2626-2628 the purge grid (and a relic's prompt) closed back to the shop.
        CurrentScreen::Shop => shop_screen::open(g),
        // :2595-2601 MAP: the overlay cancel button shown ("Return") while the map is
        // dismissable, else hidden.
        CurrentScreen::Map => {
            if g.ui.map_screen.dismissable {
                cancel_button::show(g);
            } else {
                cancel_button::hide(g);
            }
        }
        // :2619-2621
        CurrentScreen::BossReward => boss_relic_select_screen::reopen(g),
        // SETTINGS, INPUT_SETTINGS, UNLOCK and the default (NONE, FTUE, CHOOSE_ONE, TRANSFORM,
        // CREDITS, DOOR_UNLOCK, NO_INTERACT) do nothing.
        CurrentScreen::Settings
        | CurrentScreen::InputSettings
        | CurrentScreen::Unlock
        | CurrentScreen::None
        | CurrentScreen::Ftue
        | CurrentScreen::ChooseOne
        | CurrentScreen::Transform
        | CurrentScreen::Credits
        | CurrentScreen::DoorUnlock
        | CurrentScreen::NoInteract => {}
        // hideBlackScreen, the banner: display
        CurrentScreen::Grid => grid_select_screen::reopen(g),
        CurrentScreen::CardReward => {
            card_reward_screen::reopen(g);
            if g.ui.card_reward.r_item.is_some() {
                g.ui.previous_screen = Some(CurrentScreen::CombatReward);
            }
        }
        CurrentScreen::CombatReward => combat_reward_screen::reopen(g),
        // hideBlackScreen: display
        CurrentScreen::HandSelect => hand_card_select_screen::reopen(g),
        CurrentScreen::Death => death_screen::reopen(g),
    }
}

/// `genericScreenOverlayReset()` (:2640-2653). `hideBlackScreen` is display; `showCombatPanels`
/// refreshes the hand layout.
pub fn generic_screen_overlay_reset(g: &mut Game) {
    if g.ui.previous_screen.is_none() {
        if g.player.c.is_dead {
            g.ui.previous_screen = Some(CurrentScreen::Death);
        } else {
            g.ui.is_screen_up = false;
        }
    }
    if g.room.phase == RoomPhase::Combat && !g.player.c.is_dead {
        overlay_menu::show_combat_panels(g);
    }
}

/// `onModifyPower()` (:2786-2801).
pub fn on_modify_power(g: &mut Game) {
    crate::cards::card_group::apply_powers_hand(g);
    // :2789-2793 `if (player.hasPower("Focus"))` each orb's `updateDescription()`, which is where
    // an orb applies Focus (J:orbs/Lightning.java:49-52 and its likes; an `EmptyOrbSlot`'s is
    // text). The slot test stands first, so a player without orb slots does not search its
    // powers: without slots the loop runs nothing either way.
    if !g.player.orbs.is_empty()
        && crate::creature::has_power(
            g,
            crate::creature::Creature::Player,
            crate::generated::ids::PowerId::Focus,
        )
    {
        for slot in 0..g.player.orbs.len() {
            crate::orbs::update_description(g, slot);
        }
    }
    let mut mi = 0;
    while let Some(m) = g.mons.ref_at(mi) {
        let cme_len = g.mons.list.len();
        mi += 1;
        abstract_monster::apply_powers(g, m);
        crate::cme_guard!(cme_len, g.mons.list.len(), mi);
    }
}

/// The ten card pools of `AbstractDungeon` (`initializeCardPools`, :1197-1261): the reward pools
/// and their `src*` copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardPool {
    Common,
    Uncommon,
    Rare,
    Colorless,
    Curse,
    SrcCommon,
    SrcUncommon,
    SrcRare,
    SrcColorless,
    SrcCurse,
}

impl CardPool {
    /// The pool's full-content order for a run of `class` (`generated::pools`, dumped from the
    /// jar): `initializeCardPools` fills the common, uncommon and rare pools from
    /// `player.getCardPool(tmpPool)` (:1211; the class's colour, `CardLibrary.addRedCards` /
    /// `addGreenCards` / `addBlueCards` / `addPurpleCards`), the colorless and curse pools from
    /// lists every class shares. The Ironclad's row of the per-class table names the constants
    /// every reader had before the class was a parameter.
    fn generated(self, class: PlayerClass) -> &'static [CardId] {
        let by_class = class.pools();
        match self {
            CardPool::Common => by_class.common_card_pool,
            CardPool::Uncommon => by_class.uncommon_card_pool,
            CardPool::Rare => by_class.rare_card_pool,
            CardPool::Colorless => pools::COLORLESS_CARD_POOL,
            CardPool::Curse => pools::CURSE_CARD_POOL,
            CardPool::SrcCommon => by_class.src_common_card_pool,
            CardPool::SrcUncommon => by_class.src_uncommon_card_pool,
            CardPool::SrcRare => by_class.src_rare_card_pool,
            CardPool::SrcColorless => pools::SRC_COLORLESS_CARD_POOL,
            CardPool::SrcCurse => pools::SRC_CURSE_CARD_POOL,
        }
    }
}

/// A card pool as the dungeon holds it: the generated order minus the cards the O9 mask turns
/// off (`Game::content_mask`; the oracle's `O9.filterCardPools`), in order; each entry is the id
/// of the card library's instance. Every reader of a pool goes through here (not through
/// `generated::pools`), so none can forget the mask.
pub fn card_pool(g: &Game, pool: CardPool) -> impl Iterator<Item = CardId> + '_ {
    let mask = g.content_mask.as_ref();
    pool.generated(g.player.class)
        .iter()
        .copied()
        .filter(move |&id| mask.is_none_or(|m| m.card(id)))
}

/// The list `returnTrulyRandomCardInCombat` draws from: the non-HEALING cards (of type `ty`) of
/// `srcCommonCardPool`, `srcUncommonCardPool` and `srcRareCardPool`, in that order.
fn combat_draw_list(g: &Game, ty: Option<CardType>) -> impl Iterator<Item = CardId> + '_ {
    [
        CardPool::SrcCommon,
        CardPool::SrcUncommon,
        CardPool::SrcRare,
    ]
    .into_iter()
    .flat_map(move |p| card_pool(g, p))
    .filter(move |&id| {
        let d = id.def();
        ty.is_none_or(|t| d.card_type == t) && !d.base.has_tag(CardTags::Healing)
    })
}

/// How many cards `returnTrulyRandomCardInCombat` (of type `ty`) draws from now: the length of
/// Java's `list`. Not Java: the card-choice generators (CodexAction, DiscoveryAction) draw until
/// they hold three distinct cards, which never ends on a list of fewer than three (the full pools
/// always have more; only an O9 mask can leave fewer), so they stop the episode instead.
pub fn combat_draw_len(g: &Game, ty: Option<CardType>) -> usize {
    combat_draw_list(g, ty).count()
}

/// `returnTrulyRandomCardInCombat()` (:964-989) for `ty` `None`, `returnTrulyRandomCardInCombat(
/// type)` (:991-1013) for `Some(type)`: one `cardRandomRng.random(size - 1)` over
/// [`combat_draw_list`]. The pools hold the card library's instances, so the result is the
/// instance's id: the callers' `.makeCopy()` is `card_library::get_card_make_copy`. The list is
/// counted, not built (no allocation), and the draw picks its k-th entry.
/// `UnlockTracker.markCardAsSeen` (the untyped form): profile bookkeeping.
///
/// `None` when the episode stops here (`content_missing`; the caller returns at once):
/// - an empty list, where Java's `random(-1)` throws. Every type the callers ask for is in the
///   full pools, so only a mask that leaves no eligible card reaches it;
/// - a drawn card whose class is not ported, named in the message (its Java id). The pools always
///   hold the whole red pool, and that pool is complete since W3C (M2), so the Ironclad cannot
///   reach this stop: it is kept only as a guard, the one choke point where an unported pick
///   would end the episode before anything runs the card's code (`docs/PORTING.md` step 7);
///   under `masked:implemented` the pools hold only ported cards anyway (DESIGN §7.8).
pub fn return_truly_random_card_in_combat(g: &mut Game, ty: Option<CardType>) -> Option<CardId> {
    let n = combat_draw_list(g, ty).count() as i32;
    if n == 0 {
        crate::content_missing(g, "returnTrulyRandomCardInCombat: no card to draw from");
        return None;
    }
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("AbstractDungeon#returnTrulyRandomCardInCombat")
    );
    let id = combat_draw_list(g, ty)
        .nth(k as usize)
        .expect("random(n - 1) is in 0..n");
    if !abstract_card::is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return None;
    }
    // Not Java (game::Tally, the preview's counters): a random identity, with its pool.
    let pool = match ty {
        None => RandomPool::Any,
        Some(CardType::Attack) => RandomPool::Attack,
        Some(CardType::Skill) => RandomPool::Skill,
        Some(CardType::Power) => RandomPool::Power,
        Some(CardType::Curse) => RandomPool::Curse,
        Some(CardType::Status) => RandomPool::Any,
    };
    g.tally.note_random_card(id, pool);
    Some(id)
}

/// `returnTrulyRandomCard()` (:956-962): `srcCommonCardPool`, `srcUncommonCardPool` and
/// `srcRareCardPool` in that order (`card_pool`: the O9 mask applies; no HEALING filter, unlike the
/// combat form), one `cardRandomRng.random(size - 1)` pick: the library instance's id (Pandora's
/// Box makes the copy). `None` after stopping the episode where Java's `random(-1)` would throw
/// (only a mask empties the three pools).
pub fn return_truly_random_card(g: &mut Game) -> Option<CardId> {
    fn list(g: &Game) -> impl Iterator<Item = CardId> + '_ {
        [
            CardPool::SrcCommon,
            CardPool::SrcUncommon,
            CardPool::SrcRare,
        ]
        .into_iter()
        .flat_map(move |p| card_pool(g, p))
    }
    let n = list(g).count() as i32;
    if n == 0 {
        crate::content_missing(g, "returnTrulyRandomCard: no card to draw from");
        return None;
    }
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("AbstractDungeon#returnTrulyRandomCard")
    );
    let id = list(g).nth(k as usize).expect("random(n - 1) is in 0..n");
    g.tally.note_random_card(id, RandomPool::Any); // not Java: game::Tally
    Some(id)
}

// ---------------------------------------------------------------------------------------------
// Out-of-combat card draws (:868-892, 1059-1092, 1180-1184, 1617-1647) on the dungeon's pools
// (`card_pool`: the O9 mask applies). A drawn library instance is copied with `makeCopy()`
// (`card_library::get_card_make_copy`) into the card arena, where the out-of-combat card objects
// live until an obtain effect copies the value into the master deck.

/// `returnRandomCurse()` (:1180-1184): `CardLibrary.getCurse().makeCopy()` (`markCardAsSeen` is
/// profile): a new arena card.
pub fn return_random_curse(g: &mut Game) -> CardRef {
    let id = card_library::get_curse(g);
    g.tally.note_random_card(id, RandomPool::Curse); // not Java: game::Tally
    let c = card_library::get_card_make_copy_in(g, id);
    g.cards.push(c)
}

/// `getCardWithoutRng(rarity)` (:1633-1647) for CURSE: `returnRandomCurse()`. The other rarities
/// draw on the unseeded `MathUtils` (`getRandomCard(false)`) and have no in-scope caller.
pub fn get_card_without_rng_curse(g: &mut Game) -> CardRef {
    return_random_curse(g)
}

/// `returnTrulyRandomCardFromAvailable(prohibited, rng)` (:1059-1092): a CURSE gives
/// `CardLibrary.getCurse()` (on `cardRng`, not `rng`); otherwise `commonCardPool` +
/// `srcUncommonCardPool` + `srcRareCardPool` minus the cards with the prohibited id,
/// `list.get(rng.random(size - 1)).makeCopy()`. Returns the id (the caller makes the copy, as
/// `transformCard` does on top of this method's own `makeCopy()`: the extra copy only advances
/// the id counters, `IdGen`). The COLORLESS branch (`colorlessCardPool` in its current order)
/// has no seeded caller: `transformCard` sends a colorless card to
/// [`return_truly_random_colorless_card_from_available`], and the one other caller is
/// `GridCardSelectScreen`'s transform preview on a `new Random()`. Reaching it stops the episode.
pub fn return_truly_random_card_from_available(
    g: &mut Game,
    prohibited: CardId,
    stream: rng::Stream,
) -> Option<CardId> {
    match abstract_card::color(prohibited) {
        CardColor::Colorless => {
            crate::content_missing(g, "returnTrulyRandomCardFromAvailable: a colorless card");
            None
        }
        CardColor::Curse => Some(card_library::get_curse(g)),
        _ => {
            fn list(g: &Game, prohibited: CardId) -> impl Iterator<Item = CardId> + '_ {
                [CardPool::Common, CardPool::SrcUncommon, CardPool::SrcRare]
                    .into_iter()
                    .flat_map(move |p| card_pool(g, p))
                    .filter(move |&id| id != prohibited)
            }
            let n = list(g, prohibited).count() as i32;
            let k = crate::draw::random(
                g,
                stream,
                n - 1,
                site!("AbstractDungeon#returnTrulyRandomCardFromAvailable"),
            );
            let id = list(g, prohibited)
                .nth(k as usize)
                .expect("random(n - 1) is in 0..n");
            // `.makeCopy()`: the temporary copy's ids.
            let _ = card_library::get_card_make_copy_in(g, id);
            Some(id)
        }
    }
}

/// `returnTrulyRandomColorlessCardFromAvailable(prohibited, rng)`, the `AbstractCard` overload
/// (J:dungeons/AbstractDungeon.java:1047-1057): `srcColorlessCardPool` minus the cards with the
/// prohibited id (`Objects.equals` on `cardID`), `list.get(rng.random(size - 1))`. The result is
/// the library instance, whose id this returns (no copy here: `transformCard` makes the one
/// copy). `None` after stopping the episode on an empty list, where Java's `random(-1)` throws
/// (only an O9 mask can leave the pool without another card).
pub fn return_truly_random_colorless_card_from_available(
    g: &mut Game,
    prohibited: CardId,
    stream: rng::Stream,
) -> Option<CardId> {
    fn list(g: &Game, prohibited: CardId) -> impl Iterator<Item = CardId> + '_ {
        card_pool(g, CardPool::SrcColorless).filter(move |&id| id != prohibited)
    }
    let n = list(g, prohibited).count() as i32;
    if n == 0 {
        crate::content_missing(
            g,
            "returnTrulyRandomColorlessCardFromAvailable: no card to draw from",
        );
        return None;
    }
    let k = crate::draw::random(
        g,
        stream,
        n - 1,
        site!("AbstractDungeon#returnTrulyRandomColorlessCardFromAvailable"),
    );
    Some(
        list(g, prohibited)
            .nth(k as usize)
            .expect("random(n - 1) is in 0..n"),
    )
}

/// `transformCard(c, autoUpgrade, rng)` (:876-892): `transformedCard` by the card's color
/// (COLORLESS: `returnTrulyRandomColorlessCardFromAvailable(c, rng).makeCopy()`; CURSE:
/// `CardLibrary.getCurse(c, rng).makeCopy()`; else
/// `returnTrulyRandomCardFromAvailable(c, rng).makeCopy()`), `markCardAsSeen` (profile), and the
/// upgrade when `autoUpgrade && canUpgrade()`. Returns `getTransformedCard()` (:1098-1102): the
/// new arena card, or `None` when the episode stopped (an empty pool).
pub fn transform_card(
    g: &mut Game,
    c: &Card,
    auto_upgrade: bool,
    stream: rng::Stream,
) -> Option<CardRef> {
    let id = match abstract_card::color(c.id) {
        CardColor::Colorless => return_truly_random_colorless_card_from_available(g, c.id, stream)?,
        CardColor::Curse => card_library::get_curse_prohibited(g, c.id, stream),
        _ => return_truly_random_card_from_available(g, c.id, stream)?,
    };
    let mut card = card_library::get_card_make_copy_in(g, id);
    if auto_upgrade
        && abstract_card::can_upgrade(&card)
        && !abstract_card::upgrade_in(g, abstract_card::CardAt::Value(&mut card))
    {
        // Not Java: the gate stopped the episode (an unported class): the card is not made.
        return None;
    }
    Some(g.cards.push(card))
}

/// `colorlessCardPool.group`'s order (J:dungeons/AbstractDungeon.java:1149-1167): the pool as
/// `initializeCardPools` builds it ([`card_pool`] under the mask) until `returnColorlessCard`
/// shuffles it, then the shuffled order, which Java keeps (the next call shuffles it again from
/// there). Every dungeon's constructor rebuilds the pool (`initializeCardPools`, :270, :1190-1196):
/// [`ColorlessOrder::default`]. Not dumped (the canonical dump holds no card pool, and every other
/// reader of the pool sorts by id or is unseeded, see [`return_colorless_card`]); a fixed array,
/// so a game's clone allocates nothing for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorlessOrder {
    /// The pool's cards in its current order (`ids[..len]`), while `shuffled`.
    pub ids: [CardId; pools::COLORLESS_CARD_POOL.len()],
    pub len: u8,
    /// Whether `returnColorlessCard` shuffled the pool since the dungeon built it.
    pub shuffled: bool,
}

impl Default for ColorlessOrder {
    fn default() -> Self {
        ColorlessOrder {
            ids: [CardId::SwiftStrike; pools::COLORLESS_CARD_POOL.len()],
            len: 0,
            shuffled: false,
        }
    }
}

/// `returnColorlessCard(rarity)` (J:dungeons/AbstractDungeon.java:1149-1167):
/// `Collections.shuffle(colorlessCardPool.group, new java.util.Random(shuffleRng.randomLong()))`,
/// then `makeCopy()` of the first card of the rarity in the shuffled order; for a RARE with none,
/// of the first UNCOMMON; else `new SwiftStrike()` (also the result of an empty pool, whose
/// shuffle still draws the long). A new arena card.
///
/// The shuffle is in place: the pool's order is state ([`Game::colorless_order`]), as Java leaves
/// `colorlessCardPool.group` shuffled, so a second call in a dungeon (Knowing Skull gives one
/// card per ask; Match and Keep below A15 one per game) shuffles the first call's order. Only this
/// method reads the order with a seeded generator:
/// - every dungeon's constructor rebuilds the pool (`initializeCardPools`, :270, :1190-1196);
/// - the other seeded readers sort their candidates by id first (`getColorlessCardFromPool` →
///   `CardGroup.getRandomCard(true, rarity)`, J:cards/CardGroup.java:561-577: the shop, Neow);
/// - the pool's remaining readers are unseeded: `returnColorlessCard()` (:1169-1178; its one
///   caller, `CardRewardScreen.chooseOneColorless`, is deprecated and never called) and
///   `returnTrulyRandomCardFromAvailable`'s colorless branch (only `GridCardSelectScreen`'s
///   transform preview, on a `new Random()`);
/// - the canonical dump holds no card pool.
pub fn return_colorless_card(g: &mut Game, rarity: CardRarity) -> CardRef {
    let id = return_colorless_card_id(g, rarity);
    // `c.makeCopy()` of the library instance, or `new SwiftStrike()`: the same new object.
    let c = card_library::get_card_make_copy_in(g, id);
    g.cards.push(c)
}

/// [`return_colorless_card`]'s draw: the shuffle (kept as the pool's order) and the pick, without
/// the copy (the determinizer's Match and Keep re-roll makes its copies in place).
pub fn return_colorless_card_id(g: &mut Game, rarity: CardRarity) -> CardId {
    crate::world::mark(g, crate::world::WorldRead::Colorless); // not Java: crate::world
    let mut order = g.colorless_order;
    if !order.shuffled {
        let mut n = 0;
        for id in card_pool(g, CardPool::Colorless) {
            order.ids[n] = id;
            n += 1;
        }
        order.len = n as u8;
        order.shuffled = true;
    }
    let n = order.len as usize;
    let seed = rng!(
        g,
        ShuffleRng.random_long(),
        site!("AbstractDungeon#returnColorlessCard")
    );
    java_shuffle(&mut order.ids[..n], &mut JavaUtilRandom::new(seed));
    g.colorless_order = order;
    let list = &order.ids[..n];
    let first = |r: CardRarity| list.iter().copied().find(|id| id.def().rarity == r);
    first(rarity)
        .or_else(|| {
            if rarity == CardRarity::Rare {
                first(CardRarity::Uncommon)
            } else {
                None
            }
        })
        .unwrap_or(CardId::SwiftStrike)
}

/// The list `returnTrulyRandomColorlessCardInCombat` draws from: the non-HEALING cards of
/// `srcColorlessCardPool` (Bandage Up is the pool's one HEALING card), in pool order.
fn colorless_combat_draw_list(g: &Game) -> impl Iterator<Item = CardId> + '_ {
    card_pool(g, CardPool::SrcColorless).filter(|&id| !id.def().base.has_tag(CardTags::Healing))
}

/// How many cards `returnTrulyRandomColorlessCardInCombat` draws from now (Java's `list.size()`):
/// the generators that draw until they hold three distinct cards (DiscoveryAction's
/// `generateColorlessCardChoices`, ChooseOneColorless) check it first, as
/// [`combat_draw_len`] is checked for the colored pools.
pub fn colorless_combat_draw_len(g: &Game) -> usize {
    colorless_combat_draw_list(g).count()
}

/// `returnTrulyRandomColorlessCardInCombat()` (:1015-1017) and its `(Random rng)` form
/// (:1023-1033) with `rng` = `cardRandomRng` (every in-scope caller: MagnetismPower,
/// TransmutationAction, DiscoveryAction's and ChooseOneColorless's generators through the
/// no-argument form; Jack of All Trades passes `AbstractDungeon.cardRandomRng` itself): one
/// `cardRandomRng.random(size - 1)` over [`colorless_combat_draw_list`]. The pool holds the card
/// library's instances, so the result is the instance's id (the callers' `.makeCopy()` is
/// `card_library::get_card_make_copy`); the list is counted, not built.
///
/// `None` when the episode stops here (`content_missing`; the caller returns at once): an empty
/// list (Java's `random(-1)` throws: only an O9 mask that turns every colorless card off gets
/// there), or a drawn card whose class is not ported, named in the message: the colorless
/// generators are ported ahead of their pool (`docs/PORTING.md` step 7), so this is their one
/// choke point under Exact content.
pub fn return_truly_random_colorless_card_in_combat(g: &mut Game) -> Option<CardId> {
    let n = colorless_combat_draw_list(g).count() as i32;
    if n == 0 {
        crate::content_missing(
            g,
            "returnTrulyRandomColorlessCardInCombat: no card to draw from",
        );
        return None;
    }
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("AbstractDungeon#returnTrulyRandomColorlessCardInCombat")
    );
    let id = colorless_combat_draw_list(g)
        .nth(k as usize)
        .expect("random(n - 1) is in 0..n");
    if !abstract_card::is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return None;
    }
    g.tally.note_random_card(id, RandomPool::Colorless); // not Java: game::Tally
    Some(id)
}

/// `returnRandomPotion(limited)` (:842-851): a `potionRng.random(0, 99)` rarity roll (below
/// `POTION_COMMON_CHANCE` COMMON, below that plus `POTION_UNCOMMON_CHANCE` UNCOMMON, else RARE),
/// then [`return_random_potion_of`] that rarity. In combat only Entropic Brew calls it, with
/// `limited` true (J:potions/EntropicBrew.java:38); the rewards' and events' calls are M3.
pub fn return_random_potion(g: &mut Game, limited: bool) -> Potion {
    let roll = rng!(
        g,
        PotionRng.random_range(0, 99),
        site!("AbstractDungeon#returnRandomPotion")
    );
    if roll < potion_helper::POTION_COMMON_CHANCE {
        return_random_potion_of(g, PotionRarity::Common, limited)
    } else if roll < potion_helper::POTION_UNCOMMON_CHANCE + potion_helper::POTION_COMMON_CHANCE {
        return_random_potion_of(g, PotionRarity::Uncommon, limited)
    } else {
        return_random_potion_of(g, PotionRarity::Rare, limited)
    }
}

/// `returnRandomPotion(rarity, limited)` (:853-866), literally: `getRandomPotion()` until one of
/// `rarity` comes up. With `limited` the first draw is always thrown away (`spamCheck` starts
/// true), and a redraw that is Fruit Juice keeps `spamCheck` set, so Fruit Juice never comes out.
/// Java compares `temp.ID != "Fruit Juice"` by reference (javap: `ldc_w`, `if_acmpeq`); every
/// potion's `ID` is the string literal its constructor passes (J:potions/AbstractPotion.java:95,
/// 125), and the JVM interns literals across classes, so the reference test is the id test.
pub fn return_random_potion_of(g: &mut Game, rarity: PotionRarity, limited: bool) -> Potion {
    let mut temp = potion_helper::get_random_potion(g);
    let mut spam_check = limited;
    while temp.id.def().rarity != rarity || spam_check {
        spam_check = limited;
        temp = potion_helper::get_random_potion(g);
        if temp.id != PotionId::FruitJuice {
            spam_check = false;
        }
    }
    temp
}

// ---------------------------------------------------------------------------------------------
// Relic draws (:698-836).

/// `RelicLibrary.getRelic(key)` (J:helpers/RelicLibrary.java:593-605): the library's relic of
/// `key`, or `new Circlet()` for a key in no library map. The two such keys a pool draw can
/// return are its fallbacks, "Circlet" and "Red Circlet" (`RelicDef::library` `None`): an empty
/// boss pool gives a Circlet, as an empty rare pool does.
pub fn relic_library_get(key: RelicId) -> RelicId {
    if key.def().library == RelicLibrary::None {
        RelicId::Circlet
    } else {
        key
    }
}

/// `returnRandomRelic(tier)` (:698-701): `RelicLibrary.getRelic(returnRandomRelicKey(tier))
/// .makeCopy()`, a new relic object of the drawn class ([`relic_library_get`]). The log line is
/// logging.
pub fn return_random_relic(g: &mut Game, tier: RelicTier) -> Relic {
    let id = return_random_relic_key(g, tier);
    Relic::make_copy(relic_library_get(id))
}

/// `returnRandomScreenlessRelic(tier)` (:703-716): a `returnRandomRelic` redrawn while it is one
/// of the three Bottled relics or Whetstone (Calling Bell's three relics).
pub fn return_random_screenless_relic(g: &mut Game, tier: RelicTier) -> Relic {
    let mut tmp = return_random_relic(g, tier);
    while matches!(
        tmp.id,
        RelicId::BottledFlame
            | RelicId::BottledLightning
            | RelicId::BottledTornado
            | RelicId::Whetstone
    ) {
        note_rejected(g, tmp.id);
        tmp = return_random_relic(g, tier);
    }
    tmp
}

/// Not Java: a key a pool draw popped and then dropped unseen joins the determinizer's record
/// (`Game::det`, `DetRecords::rejected`); the fallback keys (Circlet, Red Circlet: in no pool)
/// are not recorded. The determinizer's own draws record a key once (`DetRecords::recording`
/// off: its record already holding the key, nothing is added).
fn note_rejected(g: &mut Game, id: RelicId) {
    if id.def().library != RelicLibrary::None && (g.det.recording || !g.det.rejected.contains(&id))
    {
        g.det.rejected.push(id);
    }
}

/// `returnRandomNonCampfireRelic(tier)` (:719-728): a `returnRandomRelic` redrawn while it is
/// Peace Pipe, Shovel or Girya (Black Star's second elite relic).
pub fn return_random_non_campfire_relic(g: &mut Game, tier: RelicTier) -> Relic {
    let mut tmp = return_random_relic(g, tier);
    while matches!(
        tmp.id,
        RelicId::PeacePipe | RelicId::Shovel | RelicId::Girya
    ) {
        note_rejected(g, tmp.id);
        tmp = return_random_relic(g, tier);
    }
    tmp
}

/// `returnRandomRelicEnd(tier)` (:730-733): the class `returnEndRandomRelicKey` names.
pub fn return_random_relic_end(g: &mut Game, tier: RelicTier) -> Relic {
    let id = return_end_random_relic_key(g, tier);
    Relic::make_copy(relic_library_get(id))
}

/// The key the two `return*RandomRelicKey` draw for `tier`: a pool's `remove(0)` (`from_end`
/// false) or `remove(size() - 1)` (`from_end` true), falling to the next tier when the pool is
/// empty: COMMON → UNCOMMON → RARE → "Circlet"; SHOP → UNCOMMON; BOSS → "Red Circlet" (:735-777,
/// :780-822). The fall-through draws through `returnRandomRelicKey` (the front) on both paths.
/// `tier` outside the five pooled tiers logs "Incorrect relic tier" and dereferences a null key.
fn draw_relic_key(g: &mut Game, tier: RelicTier, from_end: bool) -> RelicId {
    // Not Java: crate::world (a pool pop draws no random number; the pools' one reader).
    crate::world::mark(g, crate::world::WorldRead::RelicPool);
    if g.relic_pools.pool_mut(tier).is_empty() {
        match tier {
            RelicTier::Common => return_random_relic_key(g, RelicTier::Uncommon),
            RelicTier::Uncommon => return_random_relic_key(g, RelicTier::Rare),
            RelicTier::Rare => RelicId::Circlet,
            RelicTier::Shop => return_random_relic_key(g, RelicTier::Uncommon),
            RelicTier::Boss => RelicId::RedCirclet,
            RelicTier::Deprecated | RelicTier::Starter | RelicTier::Special => {
                unreachable!("pool_mut refused the tier")
            }
        }
    } else {
        let pool = g.relic_pools.pool_mut(tier);
        if from_end && tier != RelicTier::Boss {
            pool.pop().expect("non-empty")
        } else {
            // BOSS pops the front on both paths (:769).
            pool.remove(0)
        }
    }
}

/// `returnRandomRelicKey(tier)` (:780-822): the front of the tier's pool (the fall-through
/// above), then `!RelicLibrary.getRelic(retVal).canSpawn() ? returnEndRandomRelicKey(tier) :
/// retVal`.
pub fn return_random_relic_key(g: &mut Game, tier: RelicTier) -> RelicId {
    let ret_val = draw_relic_key(g, tier, false);
    if !relics::can_spawn(g, relic_library_get(ret_val)) {
        note_rejected(g, ret_val);
        return_end_random_relic_key(g, tier)
    } else {
        ret_val
    }
}

/// `returnEndRandomRelicKey(tier)` (:735-777): the back of the tier's pool (BOSS: the front),
/// then the same `canSpawn` retry on itself.
pub fn return_end_random_relic_key(g: &mut Game, tier: RelicTier) -> RelicId {
    let ret_val = draw_relic_key(g, tier, true);
    if !relics::can_spawn(g, relic_library_get(ret_val)) {
        note_rejected(g, ret_val);
        return_end_random_relic_key(g, tier)
    } else {
        ret_val
    }
}

/// `returnRandomRelicTier()` (:825-832): a `relicRng.random(0, 99)` against the act's
/// `commonRelicChance` and `uncommonRelicChance` (chests and Neow; the elite rooms have their own,
/// `monster_room_elite::return_random_relic_tier`).
pub fn return_random_relic_tier(g: &mut Game) -> RelicTier {
    let roll = rng!(
        g,
        RelicRng.random_range(0, 99),
        site!("AbstractDungeon#returnRandomRelicTier")
    );
    if roll < g.chances.common_relic {
        RelicTier::Common
    } else if roll < g.chances.common_relic + g.chances.uncommon_relic {
        RelicTier::Uncommon
    } else {
        RelicTier::Rare
    }
}

// ---------------------------------------------------------------------------------------------
// Card rewards (:1529-1596, :1601-1615, :1707-1724).

/// `getCard(rarity)` (:1601-1615): `<pool>.getRandomCard(true)`, one
/// `cardRng.random(size - 1)` into the pool (J:cards/CardGroup.java:557-559; the pools hold the
/// card library's instances, so the result is the instance's id). `None` where Java logs "No
/// rarity on getCard" (BASIC, SPECIAL) and returns null, and where the pool is empty (Java's
/// `random(-1)` throws; only an O9 mask empties a pool: the caller stops the episode).
pub fn get_card(g: &mut Game, rarity: CardRarity) -> Option<CardId> {
    get_card_on(
        g,
        rarity,
        rng::Stream::CardRng,
        site!("CardGroup#getRandomCard"),
    )
}

/// `getCard(rarity, rng)` (:1617-1631): the same draw on `rng` (`<pool>.getRandomCard(rng)`,
/// J:cards/CardGroup.java:553-555): Neow's card rewards draw on `NeowEvent.rng`, Match and Keep's
/// board on `cardRng` with its own site.
pub fn get_card_on(
    g: &mut Game,
    rarity: CardRarity,
    stream: rng::Stream,
    site: &'static str,
) -> Option<CardId> {
    let pool = match rarity {
        CardRarity::Common => CardPool::Common,
        CardRarity::Uncommon => CardPool::Uncommon,
        CardRarity::Rare => CardPool::Rare,
        CardRarity::Curse => CardPool::Curse,
        CardRarity::Basic | CardRarity::Special => return None,
    };
    let n = card_pool(g, pool).count() as i32;
    if n == 0 {
        return None;
    }
    let k = crate::draw::random(g, stream, n - 1, site);
    card_pool(g, pool).nth(k as usize)
}

/// `rollRarity()` (:1722-1724) → `rollRarity(cardRng)` (:1707-1711): `cardRng.random(99)` plus
/// `cardBlizzRandomizer`, then the room's `getCardRarity(roll)`. The `currMapNode == null`
/// fallback (:1712-1720: 3% rare, 40% rare-or-uncommon) is for a dungeon without a node, which
/// the engine never has (a scenario enters its room at step 6; a run has Neow's node). Not Java:
/// the counter read carries a hidden draw's part while `g.know.card_roll` holds one
/// (`crate::know`): a mark of the world signature.
pub fn roll_rarity(g: &mut Game) -> CardRarity {
    if g.know.card_roll.is_some() {
        crate::world::mark(g, crate::world::WorldRead::CardRoll); // not Java: crate::world
    }
    let mut roll = rng!(g, CardRng.random(99), site!("AbstractDungeon#rollRarity"));
    roll = roll.wrapping_add(g.rng.card_blizz_randomizer);
    abstract_room::get_card_rarity(g, roll)
}

// ---------------------------------------------------------------------------------------------
// The shop's pool draws (:1649-1705; M3 track S): the merchant's stock and the Courier's restock.

/// The `k`-th card of `pool`'s cards that pass `keep`, in `Collections.sort` order
/// (`AbstractCard.compareTo`: by `cardID`, the generated `sort_rank`; a pool's ids are distinct,
/// so the order is total). Counted, not sorted: no allocation.
fn kth_by_card_id(g: &Game, pool: CardPool, keep: impl Fn(CardId) -> bool, k: usize) -> CardId {
    card_pool(g, pool)
        .filter(|&c| keep(c))
        .find(|&c| {
            let rank = c.def().sort_rank;
            card_pool(g, pool)
                .filter(|&o| keep(o) && o.def().sort_rank < rank)
                .count()
                == k
        })
        .expect("k < the number of cards kept")
}

/// `<pool>.getRandomCard(type, useRng)` (J:cards/CardGroup.java:597-613): the pool's cards of
/// `ty`, `Collections.sort`ed (by `cardID`), then `cardRng.random(size - 1)` with `useRng`, else
/// `MathUtils.random(size - 1)`, the unseeded generator R-COURIER replaces with
/// `logic_unseeded.random(size - 1)` (DESIGN §4.12; its only caller is the Courier's restock;
/// recorded under the `logicUnseeded` label, traces.md §3.3).
/// `None` (Java logs "No cards left for type" and returns null) when the pool has none: no draw.
fn get_random_card_of_type(
    g: &mut Game,
    pool: CardPool,
    ty: CardType,
    use_rng: bool,
) -> Option<CardId> {
    let n = card_pool(g, pool)
        .filter(|id| id.def().card_type == ty)
        .count() as i32;
    if n == 0 {
        return None;
    }
    let k = if use_rng {
        rng!(g, CardRng.random(n - 1), site!("CardGroup#getRandomCard"))
    } else {
        crate::draw::logic_unseeded_random(g, n - 1, site!("CardGroup#getRandomCard"))
    };
    Some(kth_by_card_id(
        g,
        pool,
        |id| id.def().card_type == ty,
        k as usize,
    ))
}

/// `<pool>.getRandomCard(true, rarity)` (J:cards/CardGroup.java:561-577): the pool's cards of
/// `rarity`, `Collections.sort`ed, then `cardRng.random(size - 1)`; `None` with no draw when the
/// pool has none.
fn get_random_card_of_rarity(g: &mut Game, pool: CardPool, rarity: CardRarity) -> Option<CardId> {
    let n = card_pool(g, pool)
        .filter(|id| id.def().rarity == rarity)
        .count() as i32;
    if n == 0 {
        // logger.info("ERROR: No cards left for type: …")
        return None;
    }
    let k = rng!(g, CardRng.random(n - 1), site!("CardGroup#getRandomCard"));
    Some(kth_by_card_id(
        g,
        pool,
        |id| id.def().rarity == rarity,
        k as usize,
    ))
}

/// `getCardFromPool(rarity, type, useRng)` (:1649-1687), literally, the `switch`'s fall-through
/// included: RARE's pool, else (logged) UNCOMMON's; UNCOMMON's, else for a POWER
/// `getCardFromPool(RARE, …)`, else (logged) COMMON's; COMMON's, else for a POWER
/// `getCardFromPool(UNCOMMON, …)`, else (logged) the curse pool's; else null (`None`). Each pool
/// with a card of the type draws once ([`get_random_card_of_type`]); empty ones draw nothing.
/// The pools hold the card library's instances: the id is the instance's.
///
/// Not Java: with no POWER in the rare and uncommon pools (only an O9 mask can do that) the
/// recursion RARE → UNCOMMON → RARE never ends in Java (a `StackOverflowError`); here it stops
/// at a fixed depth with `None` (the caller stops the episode).
pub fn get_card_from_pool(
    g: &mut Game,
    rarity: CardRarity,
    ty: CardType,
    use_rng: bool,
) -> Option<CardId> {
    get_card_from_pool_at(g, rarity, ty, use_rng, 0)
}

fn get_card_from_pool_at(
    g: &mut Game,
    rarity: CardRarity,
    ty: CardType,
    use_rng: bool,
    depth: u32,
) -> Option<CardId> {
    if depth > 4 {
        return None;
    }
    let mut case = rarity;
    loop {
        match case {
            CardRarity::Rare => {
                if let Some(c) = get_random_card_of_type(g, CardPool::Rare, ty, use_rng) {
                    return Some(c);
                }
                // logger.info("ERROR: Could not find Rare card of type: …"), then fall through
                case = CardRarity::Uncommon;
            }
            CardRarity::Uncommon => {
                if let Some(c) = get_random_card_of_type(g, CardPool::Uncommon, ty, use_rng) {
                    return Some(c);
                }
                if ty == CardType::Power {
                    return get_card_from_pool_at(g, CardRarity::Rare, ty, use_rng, depth + 1);
                }
                // logger.info("ERROR: Could not find Uncommon card of type: …")
                case = CardRarity::Common;
            }
            CardRarity::Common => {
                if let Some(c) = get_random_card_of_type(g, CardPool::Common, ty, use_rng) {
                    return Some(c);
                }
                if ty == CardType::Power {
                    return get_card_from_pool_at(g, CardRarity::Uncommon, ty, use_rng, depth + 1);
                }
                // logger.info("ERROR: Could not find Common card of type: …")
                case = CardRarity::Curse;
            }
            CardRarity::Curse => {
                // `curseCardPool.getRandomCard(type, useRng)`, then the default's null.
                return get_random_card_of_type(g, CardPool::Curse, ty, use_rng);
            }
            // default: logger.info("ERROR: Default in getCardFromPool")
            CardRarity::Basic | CardRarity::Special => return None,
        }
    }
}

/// `getColorlessCardFromPool(rarity)` (:1689-1705): RARE's `colorlessCardPool.getRandomCard(
/// true, rarity)`, falling through to UNCOMMON's case, which draws for the same `rarity` again;
/// then the default's null (`None`). Only RARE and UNCOMMON are asked for.
pub fn get_colorless_card_from_pool(g: &mut Game, rarity: CardRarity) -> Option<CardId> {
    if rarity == CardRarity::Rare
        && let Some(c) = get_random_card_of_rarity(g, CardPool::Colorless, rarity)
    {
        return Some(c);
    }
    if matches!(rarity, CardRarity::Rare | CardRarity::Uncommon)
        && let Some(c) = get_random_card_of_rarity(g, CardPool::Colorless, rarity)
    {
        return Some(c);
    }
    // logger.info("ERROR: getColorlessCardFromPool")
    None
}

/// `getRewardCards()` (:1529-1596): `numCards` (3 through the relics' `changeNumberOfCardsInReward`),
/// then per card a `rollRarity` that moves `cardBlizzRandomizer` (COMMON: minus `cardBlizzGrowth`,
/// floored at `cardBlizzMaxOffset`; RARE: back to `cardBlizzStartOffset`), a `getCard(rarity)`
/// redrawn while its id is already in the list, then a `makeCopy()` of each (new card objects, in
/// the arena) and, for each copy, `rarity != RARE && cardRng.randomBoolean(cardUpgradedChance) &&
/// canUpgrade()` → `upgrade()`, else the relics' `onPreviewObtainCard` (the eggs). The `Binary`
/// mod and `UnlockTracker` are off or profile. `None` when the episode stops here
/// (`content_missing`): Prismatic Shard's `CardLibrary.getAnyColorCard` (never reached: the
/// Shard is offered in shops but its purchase is never legal, DESIGN §6 item 8), or a pool an O9
/// mask left empty.
pub fn get_reward_cards(g: &mut Game) -> Option<Vec<CardRef>> {
    let mut ret_val: Vec<CardId> = Vec::new();
    let mut num_cards = 3;
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        num_cards = relics::change_number_of_cards_in_reward(g, i, num_cards);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // ModHelper.isModEnabled("Binary"): off
    let mut n = 0;
    while n < num_cards {
        let rarity = roll_rarity(g);
        match rarity {
            CardRarity::Common => {
                // The COMMON case falls through to UNCOMMON's `break` (:1545-1551).
                g.rng.card_blizz_randomizer -= CARD_BLIZZ_GROWTH;
                if g.rng.card_blizz_randomizer <= CARD_BLIZZ_MAX_OFFSET {
                    g.rng.card_blizz_randomizer = CARD_BLIZZ_MAX_OFFSET;
                }
                // Not Java: a shown COMMON moves the public counter too (`crate::know`; a hidden
                // draw runs with the record taken out).
                crate::know::shown_common(g);
            }
            CardRarity::Uncommon => {}
            CardRarity::Rare => {
                g.rng.card_blizz_randomizer = CARD_BLIZZ_START_OFFSET;
                // Not Java: the counter is public again (`crate::know`).
                g.know.card_roll = None;
            }
            // logger.info("WTF?"): getCardRarity never returns another rarity.
            CardRarity::Basic | CardRarity::Special | CardRarity::Curse => {}
        }
        let mut card = None;
        let mut contains_dupe = true;
        while contains_dupe {
            contains_dupe = false;
            if abstract_player::has_relic(g, RelicId::PrismaticShard) {
                crate::content_missing(g, "CardLibrary.getAnyColorCard (Prismatic Shard)");
                return None;
            }
            let Some(c) = get_card(g, rarity) else {
                crate::content_missing(g, "AbstractDungeon.getCard: an empty card pool");
                return None;
            };
            card = Some(c);
            for &have in &ret_val {
                if have == c {
                    contains_dupe = true;
                    break;
                }
            }
        }
        // `if (card != null)`: always, past the stop above.
        ret_val.push(card.expect("drawn"));
        n += 1;
    }
    let mut ret_val2: Vec<CardRef> = Vec::with_capacity(ret_val.len());
    for id in ret_val {
        let c = card_library::get_card_make_copy_in(g, id);
        ret_val2.push(g.cards.push(c));
    }
    for &c in &ret_val2 {
        let chance = g.chances.card_upgraded;
        if g.cards[c].def().rarity != CardRarity::Rare
            && rng!(
                g,
                CardRng.random_boolean_chance(chance),
                site!("AbstractDungeon#getRewardCards")
            )
            && abstract_card::can_upgrade(&g.cards[c])
        {
            abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
        } else {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_preview_obtain_card(g, i, c);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
    }
    Some(ret_val2)
}

/// `rollRareOrUncommon(rareChance)` (:1726-1728): RARE on `cardRng.randomBoolean(rareChance)`,
/// else UNCOMMON.
pub fn roll_rare_or_uncommon(g: &mut Game, rare_chance: f32) -> CardRarity {
    if rng!(
        g,
        CardRng.random_boolean_chance(rare_chance),
        site!("AbstractDungeon#rollRareOrUncommon")
    ) {
        CardRarity::Rare
    } else {
        CardRarity::Uncommon
    }
}

/// `getColorlessRewardCards()` (:1482-1527), the colorless card reward (Sensory Stone's): `numCards`
/// (3 through the relics' `changeNumberOfCardsInReward`; the `Binary` mod is off), then per card
/// `rollRareOrUncommon(colorlessRareChance)`, a `getColorlessCardFromPool(rarity)` (a RARE also
/// resets `cardBlizzRandomizer` to `cardBlizzStartOffset`), redrawn while the list holds it (the
/// pool's one object per id), kept unless null; then a `makeCopy()` of each (new arena cards: no
/// upgrade roll, unlike `getRewardCards`). The `RewardItem` constructor then runs the relics'
/// `onPreviewObtainCard` ([`crate::rewards::reward_item::RewardItem::colorless`]).
///
/// Not Java: a redraw that can never leave the loop (every card the rarity can return is in the
/// list already: only an O9 mask can do that, and `ContentMask::act_closed` refuses one for
/// Sensory Stone's act) stops the episode (`content_missing`) where Java would hang; `None` then.
pub fn get_colorless_reward_cards(g: &mut Game) -> Option<Vec<CardRef>> {
    let mut ret_val: Vec<CardId> = Vec::new();
    let mut num_cards = 3;
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        num_cards = relics::change_number_of_cards_in_reward(g, i, num_cards);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // ModHelper.isModEnabled("Binary"): off
    let mut n = 0;
    while n < num_cards {
        let chance = g.chances.colorless_rare;
        let rarity = roll_rare_or_uncommon(g, chance);
        let mut card = match rarity {
            CardRarity::Uncommon => get_colorless_card_from_pool(g, rarity),
            CardRarity::Rare => {
                let c = get_colorless_card_from_pool(g, rarity);
                g.rng.card_blizz_randomizer = CARD_BLIZZ_START_OFFSET;
                // Not Java: the counter is public again (`crate::know`).
                g.know.card_roll = None;
                c
            }
            // logger.info("WTF?"): rollRareOrUncommon returns no other rarity.
            _ => None,
        };
        while let Some(c) = card
            && ret_val.contains(&c)
        {
            // logger.info("DUPE: …")
            if colorless_redraw_exhausted(g, rarity, &ret_val) {
                crate::content_missing(
                    g,
                    "getColorlessRewardCards: every card of the rarity is in the reward",
                );
                return None;
            }
            card = get_colorless_card_from_pool(g, rarity);
        }
        if let Some(c) = card {
            ret_val.push(c);
        }
        n += 1;
    }
    let mut ret_val2: Vec<CardRef> = Vec::with_capacity(ret_val.len());
    for id in ret_val {
        let c = card_library::get_card_make_copy_in(g, id);
        ret_val2.push(g.cards.push(c));
    }
    Some(ret_val2)
}

/// Whether every card `getColorlessCardFromPool(rarity)` can return is in `have`: the pool's
/// cards of `rarity` itself (the pools are the O9-masked ones). Its RARE case falls through to
/// UNCOMMON's, which asks for `rarity` again, so a RARE draws only rares; on an empty rare pool it
/// returns null and the redraw loop is never entered.
fn colorless_redraw_exhausted(g: &Game, rarity: CardRarity, have: &[CardId]) -> bool {
    card_pool(g, CardPool::Colorless)
        .filter(|id| id.def().rarity == rarity)
        .all(|id| have.contains(&id))
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:dungeons/AbstractDungeon.java:964-1013): the list
    //! `returnTrulyRandomCardInCombat` draws from (the `src` common, uncommon and rare pools in
    //! that order, HEALING cards left out, the type filter, the O9 mask) and the two places the
    //! engine stops the episode there. Lockstep sees the draws under `masked:implemented`; these
    //! pin the list where a campaign's mask would hide a mistake.

    use super::*;
    use crate::content::{ContentMask, Family};
    use crate::game::EngineError;
    use crate::generated::ids::EncounterId;
    use crate::generated::pools::{
        SRC_COMMON_CARD_POOL, SRC_RARE_CARD_POOL, SRC_UNCOMMON_CARD_POOL,
    };
    use crate::rng::Stream;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game(seed: i64, allowed: Option<&[CardId]>) -> Game {
        let spec = CombatSpec::ironclad_starter(seed, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        g.content_mask = allowed.map(|ids| {
            let mut m = ContentMask::empty();
            for id in ids {
                m.set(Family::Cards, id.index(), true);
            }
            m
        });
        g
    }

    fn counter(g: &Game) -> i32 {
        g.rng.get(Stream::CardRandomRng).counter
    }

    /// The draw is `cardRandomRng.random(size - 1)` over the pools' entries in `src` order,
    /// common before uncommon before rare, so a copy of the stream predicts the pick.
    #[test]
    fn the_list_is_the_src_pools_in_order() {
        let allowed = [
            CardId::Bludgeon,
            CardId::BloodForBlood,
            CardId::Clash,
            CardId::Anger,
        ];
        let list: Vec<CardId> = [
            SRC_COMMON_CARD_POOL,
            SRC_UNCOMMON_CARD_POOL,
            SRC_RARE_CARD_POOL,
        ]
        .iter()
        .flat_map(|p| p.iter().copied())
        .filter(|id| allowed.contains(id))
        .collect();
        assert_eq!(list.len(), 4);
        let mut seen = Vec::new();
        for seed in 0..40 {
            let mut g = game(seed, Some(&allowed));
            let mut r = *g.rng.get(Stream::CardRandomRng);
            let want = list[r.random(3) as usize];
            let got = return_truly_random_card_in_combat(&mut g, Some(CardType::Attack));
            assert_eq!(got, Some(want), "seed {seed}");
            assert_eq!(*g.rng.get(Stream::CardRandomRng), r, "one draw");
            if !seen.contains(&want) {
                seen.push(want);
            }
        }
        assert_eq!(seen.len(), 4, "every entry drawn at some seed");
    }

    /// HEALING cards (Feed, Reaper) are never in the list; the typed form keeps only its type,
    /// the untyped one every type. A list of one is still a draw (`random(0)`).
    #[test]
    fn healing_cards_and_other_types_are_left_out() {
        let allowed = [
            CardId::Feed,
            CardId::Reaper,
            CardId::Anger,
            CardId::ShrugItOff,
            CardId::Inflame,
        ];
        for (ty, want) in [
            (CardType::Attack, CardId::Anger),
            (CardType::Skill, CardId::ShrugItOff),
            (CardType::Power, CardId::Inflame),
        ] {
            let mut g = game(5, Some(&allowed));
            let before = counter(&g);
            assert_eq!(
                return_truly_random_card_in_combat(&mut g, Some(ty)),
                Some(want)
            );
            assert_eq!(counter(&g), before + 1);
        }
        let mut drawn = Vec::new();
        for seed in 0..30 {
            let mut g = game(seed, Some(&allowed));
            let id = return_truly_random_card_in_combat(&mut g, None).unwrap();
            assert!(![CardId::Feed, CardId::Reaper].contains(&id));
            if !drawn.contains(&id) {
                drawn.push(id);
            }
        }
        assert_eq!(drawn.len(), 3, "{drawn:?}");
    }

    /// Every pool reads the same way: its generated order under Exact content, the allowed
    /// cards in that order under a mask.
    #[test]
    fn card_pools_are_the_generated_orders_less_the_mask() {
        let allowed = [
            CardId::Anger,
            CardId::Clash,
            CardId::Parasite,
            CardId::BandageUp,
        ];
        let exact = game(3, None);
        let masked = game(3, Some(&allowed));
        for p in [
            CardPool::Common,
            CardPool::Uncommon,
            CardPool::Rare,
            CardPool::Colorless,
            CardPool::Curse,
            CardPool::SrcCommon,
            CardPool::SrcUncommon,
            CardPool::SrcRare,
            CardPool::SrcColorless,
            CardPool::SrcCurse,
        ] {
            let full: Vec<CardId> = card_pool(&exact, p).collect();
            assert_eq!(full, p.generated(PlayerClass::Ironclad), "{p:?}");
            let kept: Vec<CardId> = full
                .iter()
                .copied()
                .filter(|id| allowed.contains(id))
                .collect();
            assert_eq!(card_pool(&masked, p).collect::<Vec<_>>(), kept, "{p:?}");
        }
    }

    /// No eligible card: Java's `random(-1)` throws; the engine stops before drawing.
    #[test]
    fn an_empty_list_stops_the_episode() {
        let mut g = game(3, Some(&[CardId::Anger]));
        let before = counter(&g);
        assert_eq!(
            return_truly_random_card_in_combat(&mut g, Some(CardType::Power)),
            None
        );
        assert!(matches!(g.error, Some(EngineError::Unimplemented(_))));
        assert_eq!(counter(&g), before);
    }

    /// Every card of the three `src` pools is ported (the red pool, complete since M2 W3C), so
    /// the unported-pick stop cannot be reached by the Ironclad: under Exact content every draw
    /// returns its card, as in Java.
    #[test]
    fn exact_content_draws_only_ported_cards() {
        for id in combat_draw_list(&game(3, None), None) {
            assert!(abstract_card::is_implemented(id), "{id:?}");
        }
        for seed in 0..20 {
            for ty in [None, Some(CardType::Attack), Some(CardType::Power)] {
                let mut g = game(seed, None);
                let before = counter(&g);
                assert!(return_truly_random_card_in_combat(&mut g, ty).is_some());
                assert_eq!((g.error.clone(), counter(&g)), (None, before + 1));
            }
        }
    }
}
