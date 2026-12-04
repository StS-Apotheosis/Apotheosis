//! Java: com/megacrit/cardcrawl/dungeons/TheEnding.java — Act 4 (behind the final act): its
//! constructor `TheEnding(p, specialOneTimeEventList)` (:31-44, with the `AbstractDungeon` part it
//! runs first, J:dungeons/AbstractDungeon.java:244-290), the fixed map (`generateSpecialMap`,
//! :65-134), the fixed lists (three "Shield and Spear", three "The Heart") and the chances. Built
//! by `dungeons::next_dungeon` when SpireHeart's door closes behind a run holding the three keys
//! (J:screens/DoorUnlockScreen.java:148-155: `nextDungeon = "TheEnding"`). The save-file
//! constructor (:46-63) is the RunLoad path (not in scope).

use crate::dungeons::{DungeonId, abstract_dungeon};
use crate::game::{Game, LevelChances};
use crate::generated::ids::EncounterId;
use crate::map::{DungeonMap, MapEdge};
use crate::rng::StsRandom;
use crate::rooms::RoomClass;
use crate::ui::proceed_button;

/// `TheEnding.ID` (:29), `AbstractDungeon.id` while this act is built.
pub const ID: &str = "TheEnding";

/// The map's rows and columns (:67-127: five rows of seven nodes).
pub const MAP_ROWS: i32 = 5;
pub const MAP_COLUMNS: i32 = 7;

/// The node TheEnding's boss room's Proceed builds the TrueVictoryRoom at (`new MapRoomNode(3,
/// 4)`, J:ui/buttons/ProceedButton.java:210), the coordinates of the map's own victory node.
pub const TRUE_VICTORY_NODE: (i32, i32) = (3, 4);

/// `new TheEnding(p, AbstractDungeon.specialOneTimeEventList)` (J:core/CardCrawlGame.java:
/// 1159-1160): the `AbstractDungeon(NAME, "TheEnding", p, theList)` constructor
/// ([`abstract_dungeon::construct`]: `dungeonTransitionSetup` (act 4, the `cardRng` snap, the
/// heal), the fixed lists, the boss, the empty event and shrine lists, the card and potion pools,
/// the O9 filter, the map screen up), then TheEnding's own (:33-43): the level chances, `mapRng
/// = new Random(seed + actNum * 300)` (drawn by nothing: no `setEmeraldElite` here) and the fixed
/// map; `changeBGM("TheEnding")` draws nothing (J:audio/MainMusic.java:70-71). Like TheBeyond it
/// sets no `currMapNode`: the act starts in the VictoryRoom the door stood in (COMPLETE, at
/// `(-1, 15)`), so the map's row-0 click is allowed.
pub fn construct(g: &mut Game) {
    abstract_dungeon::construct(g, DungeonId::TheEnding);
    if g.error.is_some() {
        return;
    }
    // :33-39 scene.dispose(), new TheEndingScene(), fadeColor, sourceFadeColor: display.
    initialize_level_specific_chances(g);
    // :41 mapRng = new Random(Settings.seed + AbstractDungeon.actNum * 300): an int product
    // widened, then a wrapping long sum (TheCity's and TheBeyond's shape).
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.map = StsRandom::new(g.seed.wrapping_add(g.act_num.wrapping_mul(300) as i64));
    generate_special_map(g);
    // :43 CardCrawlGame.music.changeBGM(id): no draw for "TheEnding".
}

/// `generateSpecialMap()` (:65-134): five rows of seven fresh nodes; `(3, 0)` a RestRoom, `(3, 1)`
/// a ShopRoom, `(3, 2)` a MonsterRoomElite, `(3, 3)` a MonsterRoomBoss, `(3, 4)` a TrueVictoryRoom
/// (whose constructor hides the Proceed button at once: `hideInstantly`,
/// J:rooms/TrueVictoryRoom.java:14); edges rest → shop → elite (`connectNode`, :136-138) and elite
/// → boss (:81-83); no parents. Every other node has no room and no edges, and so do the boss
/// and victory nodes' own lists: the map screen never updates a node without edges
/// (`screens::dungeon_map_screen::legal`), so the boss is entered through the boss icon from row 2
/// (J:map/DungeonMap.java:61). `firstRoomChosen = false`; the logging and `fadeIn()` are display.
pub fn generate_special_map(g: &mut Game) {
    let mut m = DungeonMap::with_nodes(MAP_ROWS, MAP_COLUMNS);
    m.node_mut(3, 0).room = Some(RoomClass::RestRoom);
    m.node_mut(3, 1).room = Some(RoomClass::ShopRoom);
    m.node_mut(3, 2).room = Some(RoomClass::MonsterRoomElite);
    m.node_mut(3, 3).room = Some(RoomClass::MonsterRoomBoss);
    m.node_mut(3, 4).room = Some(RoomClass::TrueVictoryRoom);
    proceed_button::hide_instantly(g);
    m.node_mut(3, 0).add_edge(MapEdge::new(3, 0, 3, 1));
    m.node_mut(3, 1).add_edge(MapEdge::new(3, 1, 3, 2));
    m.node_mut(3, 2).add_edge(MapEdge::new(3, 2, 3, 3));
    g.map = m;
    g.first_room_chosen = false;
}

/// `initializeLevelSpecificChances()` (:140-159).
pub fn initialize_level_specific_chances(g: &mut Game) {
    g.chances = level_specific_chances(g.ascension_level);
}

/// The values `initializeLevelSpecificChances()` sets (:140-159): TheBeyond's rooms, colorless
/// and upgrade chances (`cardUpgradedChance` 0.5, 0.25 from A12), but medium chests only (0, 100,
/// 0) and uncommon relics only (0, 100, 0).
pub fn level_specific_chances(ascension: i32) -> LevelChances {
    LevelChances {
        shop_room: 0.05,
        rest_room: 0.12,
        treasure_room: 0.0,
        event_room: 0.22,
        elite_room: 0.08,
        small_chest: 0,
        medium_chest: 100,
        large_chest: 0,
        common_relic: 0,
        uncommon_relic: 100,
        rare_relic: 0,
        colorless_rare: 0.3,
        card_upgraded: if ascension >= 12 { 0.25 } else { 0.5 },
    }
}

/// `generateMonsters()` (:161-171): three "Shield and Spear" in each list, no roll.
pub fn generate_monsters(g: &mut Game) {
    g.monster_list.clear();
    g.monster_list.extend([EncounterId::ShieldAndSpear; 3]);
    g.elite_monster_list.clear();
    g.elite_monster_list
        .extend([EncounterId::ShieldAndSpear; 3]);
}

/// `initializeBoss()` (:190-195): three "The Heart".
pub fn initialize_boss(g: &mut Game) {
    g.boss_list.extend([EncounterId::TheHeart; 3]);
}

/// `initializeEventList()` (:197-199) and `initializeShrineList()` (:211-213): empty. (The
/// overrides of `generateWeakEnemies`, `generateStrongEnemies`, `generateElites` and
/// `generateExclusions`, :173-188, do nothing: the mid-act refills never run here, the lists
/// holding three entries for one elite room.)
pub fn initialize_event_list(_g: &mut Game) {}

/// `initializeShrineList()` (:211-213): empty.
pub fn initialize_shrine_list(_g: &mut Game) {}
