//! Java: com/megacrit/cardcrawl/dungeons/TheBeyond.java — the Act-3 dungeon: its constructor
//! `TheBeyond(p, specialOneTimeEventList)` (:26-39, with the `AbstractDungeon` part it runs
//! first, J:dungeons/AbstractDungeon.java:244-290) and the act's lists and chances. The save-file
//! constructor (:41-58) is the RunLoad path (not in scope).

use crate::content::{self, ActMonsterLists};
use crate::dungeons::{DungeonId, abstract_dungeon};
use crate::game::{Game, LevelChances};
use crate::generated::ids::{EncounterId, EventId};
use crate::rng::StsRandom;
use crate::{rng, site};

/// `TheBeyond.ID` (:24), `AbstractDungeon.id` while this act is built.
pub const ID: &str = "TheBeyond";

/// The act this dungeon is (`actNum` after its `dungeonTransitionSetup`).
const ACT: i32 = 3;

/// `new TheBeyond(p, AbstractDungeon.specialOneTimeEventList)` (J:core/CardCrawlGame.java:
/// 1157-1158): the `AbstractDungeon(NAME, "TheBeyond", p, theList)` constructor
/// ([`abstract_dungeon::construct`]), then TheBeyond's own (:28-38): the level chances,
/// `mapRng`, the map and the music's `miscRng` draw. Unlike TheCity it sets no `currMapNode`: the
/// act starts at the previous act's last node and room (a played run's: TheCity's boss chest at
/// `(-1, 15)`, whose room is COMPLETE, so the map's row-0 click is allowed,
/// J:map/MapRoomNode.java:282; its edgeless node connects to nothing).
pub fn construct(g: &mut Game) {
    abstract_dungeon::construct(g, DungeonId::TheBeyond);
    if g.error.is_some() {
        return;
    }
    // :28-34 scene.dispose(), new TheBeyondScene(), fadeColor, sourceFadeColor: display.
    initialize_level_specific_chances(g);
    // :36 mapRng = new Random(Settings.seed + AbstractDungeon.actNum * 200): javap `getstatic
    // actNum; sipush 200; imul; i2l; ladd`, an int product widened, then a wrapping long sum.
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.map = StsRandom::new(g.seed.wrapping_add(g.act_num.wrapping_mul(200) as i64));
    abstract_dungeon::generate_map(g);
    // :38 CardCrawlGame.music.changeBGM(id): `getSong("TheBeyond")` draws
    // `AbstractDungeon.miscRng.random(1)` (J:audio/MainMusic.java:63-69), ported as a bare draw.
    rng!(g, MiscRng.random(1), site!("MainMusic#getSong"));
}

/// `initializeLevelSpecificChances()` (:60-79).
pub fn initialize_level_specific_chances(g: &mut Game) {
    g.chances = level_specific_chances(g.ascension_level);
}

/// The values `initializeLevelSpecificChances()` sets (:60-79): Exordium's, but
/// `cardUpgradedChance` 0.5, or 0.25 from A12.
pub fn level_specific_chances(ascension: i32) -> LevelChances {
    LevelChances {
        shop_room: 0.05,
        rest_room: 0.12,
        treasure_room: 0.0,
        event_room: 0.22,
        elite_room: 0.08,
        small_chest: 50,
        medium_chest: 33,
        large_chest: 17,
        common_relic: 50,
        uncommon_relic: 33,
        rare_relic: 17,
        colorless_rare: 0.3,
        card_upgraded: if ascension >= 12 { 0.25 } else { 0.5 },
    }
}

/// `generateMonsters()` (:81-86): two weak encounters, then the strong ones, then the elites.
pub fn generate_monsters(g: &mut Game) {
    generate_weak_enemies(g, 2);
    if g.error.is_some() {
        return;
    }
    generate_strong_enemies(g, 12);
    if g.error.is_some() {
        return;
    }
    generate_elites(g, 10);
}

/// `generateWeakEnemies(count)` (:88-96): 3 Darklings, Orb Walker and 3 Shapes at 2 each (the
/// generated raw list, [`ActMonsterLists`]), normalised, then `populateMonsterList(monsters,
/// count, false)`.
pub fn generate_weak_enemies(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, ActMonsterLists::get(ACT).weak);
    abstract_dungeon::populate_monster_list(g, &monsters, count, false);
}

/// `generateStrongEnemies(count)` (:98-112): the eight strong encounters at 1 each (3 Darklings
/// among them), normalised, `populateFirstStrongEnemy(monsters, generateExclusions())`, then
/// `populateMonsterList(monsters, count, false)`. Also the mid-act refill
/// (J:dungeons/AbstractDungeon.java:1811, 1980).
pub fn generate_strong_enemies(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, ActMonsterLists::get(ACT).strong);
    let Some(exclusions) = generate_exclusions(g) else {
        return;
    };
    abstract_dungeon::populate_first_strong_enemy(g, &monsters, exclusions);
    if g.error.is_some() {
        return;
    }
    abstract_dungeon::populate_monster_list(g, &monsters, count, false);
}

/// `generateElites(count)` (:114-122): Giant Head, Nemesis, Reptomancer at 2 each, normalised,
/// `populateMonsterList(monsters, count, true)`. Also the mid-act refill
/// (J:dungeons/AbstractDungeon.java:1804, 1990).
pub fn generate_elites(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, ActMonsterLists::get(ACT).elites);
    abstract_dungeon::populate_monster_list(g, &monsters, count, true);
}

/// `generateExclusions()` (:124-139): the strong encounters the last `monsterList` entry rules
/// out ([`content::the_beyond_exclusions`]). Java's `monsterList.get(monsterList.size() - 1)`
/// throws on an empty list (an unreachable mid-act refill; DESIGN §7.8): the episode stops there
/// (`None`).
pub fn generate_exclusions(g: &mut Game) -> Option<&'static [EncounterId]> {
    match g.monster_list.last() {
        Some(&last) => Some(content::the_beyond_exclusions(last)),
        None => {
            crate::content_missing(
                g,
                "TheBeyond.generateExclusions on an empty monsterList (Java throws IndexOutOfBoundsException)",
            );
            None
        }
    }
}

/// `initializeBoss()` (:141-171): under the pinned profile every boss is seen
/// (`UnlockTracker.isBossSeen` of CROW, DONUT and WIZARD), so the list is Awakened One, Time
/// Eater, Donu and Deca, then `Collections.shuffle(bossList, new java.util.Random(monsterRng.
/// randomLong()))`. The daily-run branch draws the same; the one-boss and empty branches are
/// unreachable.
pub fn initialize_boss(g: &mut Game) {
    g.boss_list.clear();
    g.boss_list.push(EncounterId::AwakenedOne);
    g.boss_list.push(EncounterId::TimeEater);
    g.boss_list.push(EncounterId::DonuAndDeca);
    let seed = rng!(
        g,
        MonsterRng.random_long(),
        site!("TheBeyond#initializeBoss")
    );
    let mut r = crate::rng::JavaUtilRandom::new(seed);
    crate::rng::java_shuffle(&mut g.boss_list, &mut r);
}

/// `initializeEventList()` (:173-182). Secret Portal, TheBeyond's own one-time event, is in
/// `specialOneTimeEventList` (J:dungeons/AbstractDungeon.java:1442-1460).
pub fn initialize_event_list(g: &mut Game) {
    g.event_list.push(EventId::Falling); // "Falling"
    g.event_list.push(EventId::MindBloom); // "MindBloom"
    g.event_list.push(EventId::TheMoaiHead); // "The Moai Head"
    g.event_list.push(EventId::MysteriousSphere); // "Mysterious Sphere"
    g.event_list.push(EventId::SensoryStone); // "SensoryStone"
    g.event_list.push(EventId::TombOfLordRedMask); // "Tomb of Lord Red Mask"
    g.event_list.push(EventId::WindingHalls); // "Winding Halls"
}

/// `initializeShrineList()` (:194-202): TheCity's six shrines, in its order.
pub fn initialize_shrine_list(g: &mut Game) {
    g.shrine_list.push(EventId::MatchAndKeep); // "Match and Keep!"
    g.shrine_list.push(EventId::WheelOfChange); // "Wheel of Change"
    g.shrine_list.push(EventId::GoldenShrine); // "Golden Shrine"
    g.shrine_list.push(EventId::Transmorgrifier); // "Transmorgrifier"
    g.shrine_list.push(EventId::Purifier); // "Purifier"
    g.shrine_list.push(EventId::UpgradeShrine); // "Upgrade Shrine"
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:dungeons/TheBeyond.java:26-202, AbstractDungeon.java:244-290, 1104-1143):
    //! the constructor against the generated tables. The jar golden (`tests/it/dungeon.rs`,
    //! `the_beyond.jsonl`) is the authority on the whole state.

    use super::*;
    use crate::content::{ContentMask, Family};
    use crate::dungeons::build_acts_through;
    use crate::game::EngineError;
    use crate::generated::enums::CurrentScreen;
    use crate::generated::lists::ACTS;
    use crate::rng::Stream;
    use crate::rooms::RoomClass;

    fn beyond(seed: i64, ascension: i32, mask: Option<&ContentMask>) -> Game {
        let mut g = Game::new_run(seed, ascension, mask);
        build_acts_through(&mut g, 3);
        g
    }

    /// The literal lists and chances are the generated tables'; A12 halves
    /// `cardUpgradedChance` (:74-78). TheBeyond sets no `currMapNode`: the act starts where
    /// TheCity's constructor left the run (no play here: its `(0, -1)` with an `EmptyRoom`).
    #[test]
    fn lists_and_chances_match_the_generated_tables() {
        let act = &ACTS[2];
        assert_eq!(act.dungeon_id, ID);
        for asc in [0, 12] {
            let g = beyond(7, asc, None);
            assert_eq!(g.error, None);
            assert_eq!(g.act_num, 3);
            assert_eq!(g.floor_num, 34);
            assert_eq!(g.event_list, act.events);
            assert_eq!(g.shrine_list, act.shrines);
            let want = if asc >= 12 { 0.25f32 } else { 0.5 };
            assert_eq!(g.chances.card_upgraded.to_bits(), want.to_bits());
            if asc == 0 {
                assert_eq!(
                    g.chances.card_upgraded.to_bits(),
                    act.chances.card_upgraded_chance.to_bits()
                );
            }
            assert_eq!(g.chances, LevelChances::for_act(3, asc));
            let mut bosses = g.boss_list.clone();
            bosses.sort_by_key(|b| b.index());
            let mut want = act.bosses_unshuffled.to_vec();
            want.sort_by_key(|b| b.index());
            assert_eq!(bosses, want);
            assert_eq!(g.monster_list.len(), 15);
            assert_eq!(g.elite_monster_list.len(), 10);
            assert_eq!(g.curr_map_node, (0, -1));
            assert_eq!(g.room.class, RoomClass::EmptyRoom);
            assert_eq!(g.ui.screen, CurrentScreen::Map);
            assert!(g.ui.is_screen_up && !g.ui.map_screen.dismissable);
        }
    }

    /// The constructor's draws over TheCity's: `monsterRng`, a new `mapRng` (`seed + actNum *
    /// 200`), one more `miscRng.random(1)` (:38).
    #[test]
    fn the_constructors_draws() {
        let mut city = Game::new_run(13, 0, None);
        build_acts_through(&mut city, 2);
        let g = beyond(13, 0, None);
        let d = |s: Stream| g.rng.get(s).counter - city.rng.get(s).counter;
        assert!(d(Stream::MonsterRng) > 2 + 1 + 12 + 10);
        assert_eq!(d(Stream::MiscRng), 1);
        assert_eq!(d(Stream::RelicRng), 0);
        assert_ne!(g.map, city.map);
        // The map is `generateMap` on `new Random(seed + 3 * 200)` with the act's chances.
        let mut h = beyond(13, 0, None);
        let want = h.map.clone();
        h.rng.map = StsRandom::new(13 + 600);
        abstract_dungeon::generate_map(&mut h);
        assert_eq!(h.map, want);
        assert_eq!(beyond(i64::MAX, 20, None).error, None);
    }

    /// `populateMonsterList`'s repeat rules and TheBeyond's exclusions hold on the rolled lists
    /// (J:dungeons/TheBeyond.java:124-139): 3 Darklings is in both pools, and after a weak 3
    /// Darklings the first strong entry is not 3 Darklings; after a weak 3 Darklings and another
    /// weak one it may be (`populateFirstStrongEnemy` checks only the exclusions,
    /// J:dungeons/AbstractDungeon.java:1104-1111), and some seed shows it.
    #[test]
    fn rolled_lists_obey_the_repeat_and_exclusion_rules() {
        let lists = ActMonsterLists::get(ACT);
        let in_pool = |p: &[crate::generated::lists::Weighted], e: EncounterId| {
            p.iter().any(|w| w.encounter == e)
        };
        let mut darklings_then_strong = 0;
        let mut repeat_two_back = 0;
        for seed in 1..=200 {
            let g = beyond(seed, 0, None);
            let m = &g.monster_list;
            for e in &m[..2] {
                assert!(in_pool(lists.weak, *e), "seed {seed}");
            }
            for e in &m[2..] {
                assert!(in_pool(lists.strong, *e), "seed {seed}");
            }
            // Entry 2 is `populateFirstStrongEnemy`'s (only the exclusions apply); every other
            // is `populateMonsterList`'s: not the previous entry, nor (from the third on) the one
            // before it.
            for i in 1..m.len() {
                if i == 2 {
                    continue;
                }
                assert_ne!(m[i], m[i - 1], "seed {seed}");
                if i >= 3 {
                    assert_ne!(m[i], m[i - 2], "seed {seed}");
                }
            }
            assert!(!content::the_beyond_exclusions(m[1]).contains(&m[2]));
            if m[1] == EncounterId::Darklings3 {
                darklings_then_strong += 1;
            }
            if m[0] == m[2] {
                assert_eq!(m[0], EncounterId::Darklings3, "seed {seed}");
                repeat_two_back += 1;
            }
        }
        assert!(darklings_then_strong > 0);
        assert!(repeat_two_back > 0);
    }

    /// O9: a mask that closes Act 3 but not Act 2 stops at TheBeyond's constructor; one weak
    /// encounter left is too few (it rolls 2).
    #[test]
    fn a_mask_that_closes_act_3_stops_there() {
        let mut m = ContentMask::all();
        for e in [EncounterId::OrbWalker, EncounterId::Shapes3] {
            m.set(Family::Encounters, e.index(), false);
        }
        assert_eq!(m.act_closed(2), None);
        assert_eq!(
            m.act_closed(3).unwrap(),
            "masked bitset closes act 3: fewer than 2 allowed weak encounters (1)"
        );
        let g = beyond(4, 0, Some(&m));
        assert_eq!(
            g.error,
            Some(EngineError::Unimplemented(
                "masked bitset closes act 3 (DESIGN §7.8: UNIMPLEMENTED ActLists)"
            ))
        );
        assert_eq!(g.act_num, 2);
    }
}
