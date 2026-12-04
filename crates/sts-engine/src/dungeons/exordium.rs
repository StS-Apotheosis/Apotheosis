//! Java: com/megacrit/cardcrawl/dungeons/Exordium.java — the Act-1 dungeon: its constructor
//! `Exordium(p, emptyList)` (:30-61, with the `AbstractDungeon` part it runs first,
//! J:dungeons/AbstractDungeon.java:230-290) and the act's lists and chances. The save-file
//! constructor (:63-82) is the RunLoad path (M5).

use crate::content;
use crate::dungeons::{DungeonId, abstract_dungeon};
use crate::game::{Game, LevelChances};
use crate::generated::ids::{EncounterId, EventId};
use crate::rng::StsRandom;
use crate::rooms::Room;
use crate::{rng, site};

/// `Exordium.ID` (:26), `AbstractDungeon.id` while this act is built.
pub const ID: &str = "Exordium";

/// `new Exordium(p, new ArrayList<>())`: the `AbstractDungeon(NAME, "Exordium", p, emptyList)`
/// constructor (J:dungeons/AbstractDungeon.java:244-290, [`abstract_dungeon::construct`]), then
/// Exordium's own (:30-61). The player exists (`new_run`'s `createCharacter`); the game ends at
/// Neow's room, `currMapNode (0, -1)`. Under an O9 mask (`Game::content_mask`) the filter runs at
/// DESIGN §7.8's points.
pub fn construct(g: &mut Game) {
    construct_with(g, crate::dungeons::Map::Generate);
}

/// [`construct`], with `generateMap` skipped for [`crate::dungeons::Map::Skip`] (a combat
/// scenario's run, `dungeons::new_run_without_map`).
pub fn construct_with(g: &mut Game, map: crate::dungeons::Map) {
    // ---- AbstractDungeon(name, levelId, p, newSpecialOneTimeEventList) (:244-290)
    abstract_dungeon::construct(g, DungeonId::Exordium);
    if g.error.is_some() {
        return;
    }

    // ---- Exordium(p, emptyList) (:30-61)
    abstract_dungeon::initialize_relic_list(g);
    // :33-48 blightPool.clear() (Endless off: the else branch), the scene, fadeColor,
    // sourceFadeColor: display.
    abstract_dungeon::initialize_special_one_time_event_list(g);
    // DESIGN §7.8: the mask filters `specialOneTimeEventList` right after Exordium fills it
    // (nothing reads it before the first map click).
    if let Some(m) = &g.content_mask {
        g.special_one_time_event_list.retain(|&e| m.event(e));
    }
    initialize_level_specific_chances(g);
    // :50 mapRng = new Random(Settings.seed + AbstractDungeon.actNum): `Long + int` (javap:
    // `i2l; ladd`), a wrapping long sum.
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.map = StsRandom::new(g.seed.wrapping_add(g.act_num as i64));
    if map == crate::dungeons::Map::Generate {
        abstract_dungeon::generate_map(g);
    }
    // :52 CardCrawlGame.music.changeBGM(id): `MusicMaster.changeBGM` always builds a `new
    // MainMusic(key)` (J:audio/MusicMaster.java:129-131), whose `getSong("Exordium")` picks the
    // track with `AbstractDungeon.miscRng.random(1)` (J:audio/MainMusic.java:47-55): a cosmetic
    // choice on a logic stream, so the draw is ported (the track is not). The per-floor reseed of
    // the first room transition makes it inert past Neow.
    rng!(g, MiscRng.random(1), site!("MainMusic#getSong"));
    g.curr_map_node = (0, -1);
    // :54-60 !Settings.isShowBuild && TipTracker.tips.get("NEOW_SKIP") (the pinned profile's
    // tip is true): new NeowRoom(false); SaveHelper.saveIfAppropriate: O7 stubs the saver. The
    // EmptyRoom branch is unreachable under the profile.
    g.room = Room::neow_room();
    // `new NeowEvent(false)` and its `onEnterRoom()` in the NeowRoom constructor
    // (J:neow/NeowRoom.java:8-12).
    crate::rooms::neow_room::neow_event_in(g);
}

/// `initializeLevelSpecificChances()` (:85-99).
pub fn initialize_level_specific_chances(g: &mut Game) {
    g.chances = level_specific_chances();
}

/// The values `initializeLevelSpecificChances()` sets (:85-99); none depends on the level.
pub fn level_specific_chances() -> LevelChances {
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
        card_upgraded: 0.0,
    }
}

/// `generateMonsters()` (:102-106).
pub fn generate_monsters(g: &mut Game) {
    generate_weak_enemies(g, 3);
    if g.error.is_some() {
        return;
    }
    generate_strong_enemies(g, 12);
    if g.error.is_some() {
        return;
    }
    generate_elites(g, 10);
}

/// `generateWeakEnemies(count)` (:109-117): Cultist 2, Jaw Worm 2, 2 Louse 2, Small Slimes 2
/// (the generated raw list, `content::Act1Lists::weak`), normalised, then
/// `populateMonsterList(monsters, count, false)`.
pub fn generate_weak_enemies(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, content::Act1Lists::get().weak);
    abstract_dungeon::populate_monster_list(g, &monsters, count, false);
}

/// `generateStrongEnemies(count)` (:120-134): the ten strong encounters at their weights
/// (`Act1Lists::strong`), normalised, `populateFirstStrongEnemy(monsters, generateExclusions())`,
/// then `populateMonsterList(monsters, count, false)`. Also the mid-act refill
/// (J:dungeons/AbstractDungeon.java:1811, 1980).
pub fn generate_strong_enemies(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, content::Act1Lists::get().strong);
    let Some(exclusions) = generate_exclusions(g) else {
        return;
    };
    abstract_dungeon::populate_first_strong_enemy(g, &monsters, exclusions);
    if g.error.is_some() {
        return;
    }
    abstract_dungeon::populate_monster_list(g, &monsters, count, false);
}

/// `generateElites(count)` (:137-144): Gremlin Nob, Lagavulin, 3 Sentries at 1 each
/// (`Act1Lists::elites`), normalised, `populateMonsterList(monsters, count, true)`. Also the
/// mid-act refill (J:dungeons/AbstractDungeon.java:1804, 1990).
pub fn generate_elites(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, content::Act1Lists::get().elites);
    abstract_dungeon::populate_monster_list(g, &monsters, count, true);
}

/// `generateExclusions()` (:147-170): the strong encounters the last `monsterList` entry rules
/// out ([`content::exordium_exclusions`]). Java reads `monsterList.get(monsterList.size() - 1)`,
/// which throws on an empty list (the mid-act `generateStrongEnemies(12)` with nothing left;
/// DESIGN §7.8): the episode stops there (`None`).
pub fn generate_exclusions(g: &mut Game) -> Option<&'static [EncounterId]> {
    match g.monster_list.last() {
        Some(&last) => Some(content::exordium_exclusions(last)),
        None => {
            crate::content_missing(
                g,
                "Exordium.generateExclusions on an empty monsterList (Java throws IndexOutOfBoundsException)",
            );
            None
        }
    }
}

/// `initializeBoss()` (:173-209): under the pinned profile every boss is seen (`notes/design.md`
/// "Scope details"), so the list is The Guardian, Hexaghost, Slime Boss, then
/// `Collections.shuffle(bossList, new java.util.Random(monsterRng.randomLong()))`. The daily-run
/// branch draws the same; the one-boss, empty and demo branches are unreachable.
pub fn initialize_boss(g: &mut Game) {
    g.boss_list.clear();
    g.boss_list.push(EncounterId::TheGuardian);
    g.boss_list.push(EncounterId::Hexaghost);
    g.boss_list.push(EncounterId::SlimeBoss);
    let seed = rng!(
        g,
        MonsterRng.random_long(),
        site!("Exordium#initializeBoss")
    );
    let mut r = crate::rng::JavaUtilRandom::new(seed);
    crate::rng::java_shuffle(&mut g.boss_list, &mut r);
}

/// `initializeEventList()` (:212-224).
pub fn initialize_event_list(g: &mut Game) {
    g.event_list.push(EventId::BigFish); // "Big Fish"
    g.event_list.push(EventId::TheCleric); // "The Cleric"
    g.event_list.push(EventId::DeadAdventurer); // "Dead Adventurer"
    g.event_list.push(EventId::GoldenIdol); // "Golden Idol"
    g.event_list.push(EventId::GoldenWing); // "Golden Wing"
    g.event_list.push(EventId::WorldOfGoop); // "World of Goop"
    g.event_list.push(EventId::LiarsGame); // "Liars Game"
    g.event_list.push(EventId::LivingWall); // "Living Wall"
    g.event_list.push(EventId::Mushrooms); // "Mushrooms"
    g.event_list.push(EventId::ScrapOoze); // "Scrap Ooze"
    g.event_list.push(EventId::ShiningLight); // "Shining Light"
}

/// `initializeShrineList()` (:227-234).
pub fn initialize_shrine_list(g: &mut Game) {
    g.shrine_list.push(EventId::MatchAndKeep); // "Match and Keep!"
    g.shrine_list.push(EventId::GoldenShrine); // "Golden Shrine"
    g.shrine_list.push(EventId::Transmorgrifier); // "Transmorgrifier"
    g.shrine_list.push(EventId::Purifier); // "Purifier"
    g.shrine_list.push(EventId::UpgradeShrine); // "Upgrade Shrine"
    g.shrine_list.push(EventId::WheelOfChange); // "Wheel of Change"
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:dungeons/Exordium.java:30-234, AbstractDungeon.java:230-290, 1104-1143,
    //! 1294-1424, 1442-1482, 2683-2732): the constructor against the generated tables and the
    //! jar's seed-1 relic sample; the ascension run-start effects; the O9 points. The jar golden
    //! (`tests/it/dungeon.rs`) is the authority on the whole state; these pin the pieces lockstep
    //! does not see one by one.

    use super::*;
    use crate::content::{ContentMask, Family};
    use crate::game::EngineError;
    use crate::generated::enums::CurrentScreen;
    use crate::generated::ids::{CardId, PotionId, RelicId};
    use crate::generated::lists::{ACTS, SPECIAL_ONE_TIME_EVENTS};
    use crate::generated::pools::seed_sample;
    use crate::rng::Stream;
    use crate::rooms::RoomClass;

    /// The literal lists and chances are the generated tables' (`cargo xtask gen-data` recorded
    /// them from the same constructor).
    #[test]
    fn lists_and_chances_match_the_generated_tables() {
        let g = Game::new_run(7, 0, None);
        assert_eq!(g.error, None);
        let act = &ACTS[0];
        assert_eq!(g.event_list, act.events);
        assert_eq!(g.shrine_list, act.shrines);
        assert_eq!(g.special_one_time_event_list, SPECIAL_ONE_TIME_EVENTS);
        let c = act.chances;
        assert_eq!(g.chances.shop_room.to_bits(), c.shop_room_chance.to_bits());
        assert_eq!(g.chances.rest_room.to_bits(), c.rest_room_chance.to_bits());
        assert_eq!(
            g.chances.treasure_room.to_bits(),
            c.treasure_room_chance.to_bits()
        );
        assert_eq!(
            g.chances.event_room.to_bits(),
            c.event_room_chance.to_bits()
        );
        assert_eq!(
            g.chances.elite_room.to_bits(),
            c.elite_room_chance.to_bits()
        );
        assert_eq!(
            g.chances.colorless_rare.to_bits(),
            c.colorless_rare_chance.to_bits()
        );
        assert_eq!(
            g.chances.card_upgraded.to_bits(),
            c.card_upgraded_chance.to_bits()
        );
        assert_eq!(g.chances.small_chest, c.small_chest_chance);
        assert_eq!(g.chances.medium_chest, c.medium_chest_chance);
        assert_eq!(g.chances.large_chest, c.large_chest_chance);
        assert_eq!(g.chances.common_relic, c.common_relic_chance);
        assert_eq!(g.chances.uncommon_relic, c.uncommon_relic_chance);
        assert_eq!(g.chances.rare_relic, c.rare_relic_chance);
        assert_eq!(
            crate::game::SHRINE_CHANCE.to_bits(),
            c.shrine_chance.to_bits()
        );
        // The boss list before its shuffle is the generated one.
        let mut bosses = g.boss_list.clone();
        bosses.sort_by_key(|b| b.index());
        let mut want = act.bosses_unshuffled.to_vec();
        want.sort_by_key(|b| b.index());
        assert_eq!(bosses, want);
        assert_eq!(g.boss_key, Some(g.boss_list[0]));
        // 3 weak + 1 first strong + 12 strong; 10 elites.
        assert_eq!(g.monster_list.len(), 16);
        assert_eq!(g.elite_monster_list.len(), 10);
        assert_eq!(g.act_num, 1);
        assert_eq!(g.floor_num, 0);
        assert_eq!(g.curr_map_node, (0, -1));
        assert_eq!(g.room.class, RoomClass::NeowRoom);
        assert!(!g.first_room_chosen);
        assert!(g.path_x.is_empty() && g.path_y.is_empty());
        assert_eq!(g.ui.screen, CurrentScreen::None);
        assert!(!g.ui.is_screen_up);
    }

    /// The jar's seed-1 sample (`generated::pools::seed_sample`): the five pools after
    /// `initializeRelicList`, equal here, Prismatic Shard (a shop relic) included: it stays in the
    /// shop pool as in the game (its purchase is never legal, DESIGN §6 item 8). The player's
    /// Burning Blood is in no pool.
    #[test]
    fn relic_pools_for_seed_1_are_the_jars_sample() {
        let g = Game::new_run(seed_sample::SEED, 0, None);
        assert_eq!(g.relic_pools.common, seed_sample::COMMON_RELIC_POOL);
        assert_eq!(g.relic_pools.uncommon, seed_sample::UNCOMMON_RELIC_POOL);
        assert_eq!(g.relic_pools.rare, seed_sample::RARE_RELIC_POOL);
        assert_eq!(g.relic_pools.boss, seed_sample::BOSS_RELIC_POOL);
        assert!(seed_sample::SHOP_RELIC_POOL.contains(&RelicId::PrismaticShard));
        assert_eq!(g.relic_pools.shop, seed_sample::SHOP_RELIC_POOL);
        assert_eq!(g.relics_to_remove_on_start, [RelicId::BurningBlood]);
        // Five relicRng draws; otherwise only monsterRng (the lists and the boss shuffle), mapRng
        // and miscRng (the music pick) are drawn.
        assert_eq!(g.rng.get(Stream::RelicRng).counter, 5);
        for s in [
            Stream::EventRng,
            Stream::MerchantRng,
            Stream::CardRng,
            Stream::TreasureRng,
            Stream::PotionRng,
            Stream::MonsterHpRng,
            Stream::AiRng,
            Stream::ShuffleRng,
            Stream::CardRandomRng,
        ] {
            assert_eq!(g.rng.get(s).counter, 0, "{s:?}");
        }
        // The music pick (J:audio/MainMusic.java:50).
        assert_eq!(g.rng.get(Stream::MiscRng).counter, 1);
        assert!(g.rng.get(Stream::MapRng).counter > 0);
        assert!(g.rng.get(Stream::MonsterRng).counter > 16 + 10);
    }

    /// The player at Neow (createCharacter, initializeStarterDeck, dungeonTransitionSetup): A0
    /// is 80/80, 99 gold, 3 slots, the ten starter cards and Burning Blood; A20 loses 5 max HP
    /// (A14), starts at round(75 * 0.9) = 68 (A6), has Ascender's Bane on top of the deck (A10)
    /// and one slot fewer (A11).
    #[test]
    fn ascension_run_start_effects() {
        let g = Game::new_run(3, 0, None);
        assert_eq!(
            (g.player.c.hp, g.player.c.max_hp, g.player.c.gold),
            (80, 80, 99)
        );
        assert_eq!(g.player.potion_slots, 3);
        assert_eq!(g.player.potions.len(), 3);
        assert_eq!((g.player.energy_master, g.player.master_hand_size), (3, 5));
        let deck: Vec<CardId> = g.player.master_deck.iter().map(|c| c.id).collect();
        assert_eq!(deck.len(), 10);
        assert_eq!(deck.iter().filter(|&&c| c == CardId::StrikeR).count(), 5);
        assert_eq!(deck.iter().filter(|&&c| c == CardId::DefendR).count(), 4);
        assert_eq!(deck[9], CardId::Bash);
        assert_eq!(
            g.player.relics.iter().map(|r| r.id).collect::<Vec<_>>(),
            [RelicId::BurningBlood]
        );
        assert!(g.player.relics[0].is_done && g.player.relics[0].is_obtained);
        let g = Game::new_run(3, 20, None);
        assert_eq!((g.player.c.hp, g.player.c.max_hp), (68, 75));
        assert_eq!(g.player.potion_slots, 2);
        assert_eq!(g.player.potions.len(), 2);
        let deck: Vec<CardId> = g.player.master_deck.iter().map(|c| c.id).collect();
        assert_eq!(deck.len(), 11);
        assert_eq!(deck[0], CardId::AscendersBane);
        // Note For Yourself (J:dungeons/AbstractDungeon.java:1453-1480) is off from A15, on at
        // A0, and on at A1-A14 under the pinned profile, whose Ironclad reached A20 (its
        // `ASCENSION_LEVEL` pref is 20: notes/archive/m3.review.md item 24b, B2). In the list it sits
        // after N'loth, before SecretPortal.
        let note = |g: &Game| {
            g.special_one_time_event_list
                .contains(&EventId::NoteForYourself)
        };
        assert!(!note(&g), "A20");
        for level in [0, 1, 5, 10, 14] {
            let g = Game::new_run(3, level, None);
            assert!(note(&g), "A{level}");
            let l = &g.special_one_time_event_list;
            let at = l
                .iter()
                .position(|&e| e == EventId::NoteForYourself)
                .unwrap();
            assert_eq!(
                (l[at - 1], l[at + 1]),
                (EventId::Nloth, EventId::SecretPortal),
                "A{level}"
            );
        }
        for level in [15, 19] {
            assert!(!note(&Game::new_run(3, level, None)), "A{level}");
        }
        let g = Game::new_run(3, 5, None);
        assert_eq!((g.player.c.hp, g.player.c.max_hp), (80, 80));
        let g = Game::new_run(3, 6, None);
        assert_eq!((g.player.c.hp, g.player.c.max_hp), (72, 80));
        assert_eq!(g.player.potion_slots, 3);
        // A1 doubles the elite count: more MonsterRoomElite nodes than A0 on the same seed, on
        // average; here only the round.
        let a0 = Game::new_run(3, 0, None);
        let a1 = Game::new_run(3, 1, None);
        let elites = |g: &Game| {
            g.map
                .rows()
                .iter()
                .flatten()
                .filter(|n| n.room == Some(RoomClass::MonsterRoomElite))
                .count()
        };
        assert!(
            elites(&a1) >= elites(&a0),
            "{} vs {}",
            elites(&a1),
            elites(&a0)
        );
    }

    /// `populateMonsterList`'s repeat rules (J:dungeons/AbstractDungeon.java:1113-1143) hold on
    /// the rolled lists: no entry equals the previous one, nor (hallway) the one before it; the
    /// first strong encounter is outside the last weak one's exclusions; the weak entries come
    /// from the weak pool and the rest from the strong pool.
    #[test]
    fn rolled_lists_obey_the_repeat_and_exclusion_rules() {
        let lists = content::Act1Lists::get();
        let in_pool = |p: &[crate::generated::lists::Weighted], e: EncounterId| {
            p.iter().any(|w| w.encounter == e)
        };
        for seed in 1..=200 {
            let g = Game::new_run(seed, 0, None);
            let m = &g.monster_list;
            assert_eq!(m.len(), 16);
            for e in &m[..3] {
                assert!(in_pool(lists.weak, *e), "seed {seed}");
            }
            for e in &m[3..] {
                assert!(in_pool(lists.strong, *e), "seed {seed}");
            }
            for i in 1..m.len() {
                assert_ne!(m[i], m[i - 1], "seed {seed}");
                if i >= 2 {
                    assert_ne!(m[i], m[i - 2], "seed {seed}");
                }
            }
            assert!(
                !content::exordium_exclusions(m[2]).contains(&m[3]),
                "seed {seed}: {:?} after {:?}",
                m[3],
                m[2]
            );
            let e = &g.elite_monster_list;
            assert_eq!(e.len(), 10);
            for i in 1..e.len() {
                assert_ne!(e[i], e[i - 1], "seed {seed}");
                assert!(in_pool(lists.elites, e[i]));
            }
        }
    }

    /// O9 (DESIGN §7.8): under a mask the pools are rolled over allowed encounters only (before
    /// `normalizeWeights`, at full length), the boss list and event lists are filtered with the
    /// boss key reset, the potion pool and the relic pools lose their masked-off entries, and the
    /// card pools read filtered. relicRng still draws five times.
    #[test]
    fn the_mask_filters_at_the_constructor_points() {
        let mut m = ContentMask::all();
        for e in [
            EncounterId::GremlinGang,
            EncounterId::Looter,
            EncounterId::LargeSlime,
            EncounterId::ExordiumThugs,
            EncounterId::Lagavulin,
            EncounterId::TheGuardian,
            EncounterId::Hexaghost,
        ] {
            m.set(Family::Encounters, e.index(), false);
        }
        m.set(Family::Events, EventId::BigFish.index(), false);
        m.set(Family::Events, EventId::MatchAndKeep.index(), false);
        m.set(Family::Events, EventId::Lab.index(), false);
        m.set(Family::Relics, RelicId::Akabeko.index(), false);
        m.set(Family::Relics, RelicId::Anchor.index(), false);
        m.set(Family::Potions, PotionId::FruitJuice.index(), false);
        m.set(Family::Cards, CardId::Anger.index(), false);
        assert_eq!(m.act1_closed(), None);
        for seed in 1..=40 {
            let g = Game::new_run(seed, 0, Some(&m));
            assert_eq!(g.error, None, "seed {seed}");
            assert_eq!(g.monster_list.len(), 16);
            assert_eq!(g.elite_monster_list.len(), 10);
            for e in g.monster_list.iter().chain(&g.elite_monster_list) {
                assert!(m.encounter(*e), "seed {seed}: {e:?}");
            }
            assert_eq!(g.boss_list, [EncounterId::SlimeBoss]);
            assert_eq!(g.boss_key, Some(EncounterId::SlimeBoss));
            assert!(!g.event_list.contains(&EventId::BigFish));
            assert_eq!(g.event_list.len(), 10);
            assert!(!g.shrine_list.contains(&EventId::MatchAndKeep));
            assert_eq!(g.shrine_list.len(), 5);
            assert!(!g.special_one_time_event_list.contains(&EventId::Lab));
            assert_eq!(g.special_one_time_event_list.len(), 13);
            assert!(!g.potion_pool.contains(&PotionId::FruitJuice));
            assert_eq!(g.potion_pool.len(), 32);
            assert!(!g.relic_pools.common.contains(&RelicId::Akabeko));
            assert!(!g.relic_pools.common.contains(&RelicId::Anchor));
            assert_eq!(
                &g.relics_to_remove_on_start[..],
                [RelicId::Akabeko, RelicId::Anchor, RelicId::BurningBlood]
            );
            assert_eq!(g.rng.get(Stream::RelicRng).counter, 5);
            assert!(
                abstract_dungeon::card_pool(&g, abstract_dungeon::CardPool::Common)
                    .all(|c| c != CardId::Anger)
            );
        }
        // The exact run of the same seed draws monsterRng differently (the subset renormalises).
        let exact = Game::new_run(5, 0, None);
        let masked = Game::new_run(5, 0, Some(&m));
        assert_ne!(exact.monster_list, masked.monster_list);
    }

    /// A mask that closes Act 1 (too few elites, or no boss) ends the episode at the constructor
    /// instead of looping (DESIGN §7.8 "When a list cannot be filled"); the message is the
    /// oracle's `checkDungeon` refusal.
    #[test]
    fn a_closed_mask_stops_the_episode() {
        let mut m = ContentMask::all();
        m.set(Family::Encounters, EncounterId::Lagavulin.index(), false);
        m.set(Family::Encounters, EncounterId::Sentries3.index(), false);
        assert_eq!(
            m.act1_closed().unwrap(),
            "masked bitset closes act 1: fewer than 2 allowed elite encounters (1)"
        );
        let g = Game::new_run(1, 0, Some(&m));
        assert!(matches!(g.error, Some(EngineError::Unimplemented(_))));
        assert!(g.monster_list.is_empty() && g.map.is_empty());
        let mut m = ContentMask::all();
        for b in [
            EncounterId::TheGuardian,
            EncounterId::Hexaghost,
            EncounterId::SlimeBoss,
        ] {
            m.set(Family::Encounters, b.index(), false);
        }
        assert_eq!(
            m.act1_closed().unwrap(),
            "masked bitset closes act 1: no allowed boss encounter"
        );
        assert!(ContentMask::all().act1_closed().is_none());
        assert!(ContentMask::implemented().act1_closed().is_none());
        // A pool rule (S1 of the format-2 review): no common potion would hang the first
        // common potion draw (`returnRandomPotion(COMMON, …)`), so the run stops before it starts.
        let mut m = ContentMask::all();
        for &q in crate::generated::pools::POTION_POOL {
            if q.def().rarity == crate::generated::enums::PotionRarity::Common {
                m.set(Family::Potions, q.index(), false);
            }
        }
        assert_eq!(
            m.act1_closed().unwrap(),
            "masked bitset closes act 1: no allowed common potion"
        );
        let g = Game::new_run(1, 0, Some(&m));
        assert!(matches!(g.error, Some(EngineError::Unimplemented(_))));
    }

    /// The mid-act refills (J:dungeons/AbstractDungeon.java:1978-1996): an empty elite list is
    /// regenerated with ten elites and the room takes its head; an empty monster list makes
    /// `generateExclusions` throw in Java, so the engine stops the episode there.
    #[test]
    fn room_creation_refills_empty_lists() {
        let mut g = Game::new_run(9, 0, None);
        g.elite_monster_list.clear();
        let c = g.rng.get(Stream::MonsterRng).counter;
        abstract_dungeon::get_elite_monster_for_room_creation(&mut g);
        assert_eq!(g.error, None);
        assert_eq!(g.elite_monster_list.len(), 10);
        assert_eq!(g.last_combat_metric_key, Some(g.elite_monster_list[0]));
        assert!(g.rng.get(Stream::MonsterRng).counter >= c + 10);
        assert!(!g.mons.list.is_empty());
        let mut g = Game::new_run(9, 0, None);
        g.monster_list.clear();
        abstract_dungeon::get_monster_for_room_creation(&mut g);
        assert!(matches!(g.error, Some(EngineError::Unimplemented(_))));
        assert!(g.monster_list.is_empty());
    }

    /// `new_run` is a pure function of (seed, ascension, mask).
    #[test]
    fn new_run_is_deterministic() {
        for seed in [1, 2, 1_000_000_000_000_000, i64::MAX] {
            let a = Game::new_run(seed, 20, None);
            let b = Game::new_run(seed, 20, None);
            assert_eq!(a.map, b.map);
            assert_eq!(a.monster_list, b.monster_list);
            assert_eq!(a.relic_pools, b.relic_pools);
            assert_eq!(a.rng, b.rng);
        }
        // Different seeds give different maps (the generator reads mapRng).
        assert_ne!(Game::new_run(1, 0, None).map, Game::new_run(2, 0, None).map);
    }
}
