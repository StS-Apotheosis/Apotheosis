//! Java: com/megacrit/cardcrawl/dungeons/TheCity.java — the Act-2 dungeon: its constructor
//! `TheCity(p, specialOneTimeEventList)` (:28-43, with the `AbstractDungeon` part it runs first,
//! J:dungeons/AbstractDungeon.java:244-290) and the act's lists and chances. The save-file
//! constructor (:45-61) is the RunLoad path (not in scope).

use crate::content::{self, ActMonsterLists};
use crate::dungeons::{DungeonId, abstract_dungeon};
use crate::game::{Game, LevelChances};
use crate::generated::ids::{EncounterId, EventId};
use crate::rng::StsRandom;
use crate::rooms::Room;
use crate::{rng, site};

/// `TheCity.ID` (:26), `AbstractDungeon.id` while this act is built.
pub const ID: &str = "TheCity";

/// The act this dungeon is (`actNum` after its `dungeonTransitionSetup`).
const ACT: i32 = 2;

/// `new TheCity(p, AbstractDungeon.specialOneTimeEventList)` (J:core/CardCrawlGame.java:
/// 1155-1156): the `AbstractDungeon(NAME, "TheCity", p, theList)` constructor
/// ([`abstract_dungeon::construct`]: `dungeonTransitionSetup`, the monster lists, the boss, the
/// event and shrine lists, the card and potion pools, the O9 filter at `BlightHelper.initialize`,
/// the map screen up), then TheCity's own (:30-43): the level chances, `mapRng`, the map, the
/// music's `miscRng` draw and the act's first node, `(0, -1)` with an `EmptyRoom`. The relic
/// pools and `specialOneTimeEventList` carry over from the run (only Exordium builds them).
pub fn construct(g: &mut Game) {
    abstract_dungeon::construct(g, DungeonId::TheCity);
    if g.error.is_some() {
        return;
    }
    // :30-36 scene.dispose(), new TheCityScene(), fadeColor, sourceFadeColor: display.
    initialize_level_specific_chances(g);
    // :38 mapRng = new Random(Settings.seed + AbstractDungeon.actNum * 100): javap `getstatic
    // actNum; bipush 100; imul; i2l; ladd`, an int product widened, then a wrapping long sum.
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.map = StsRandom::new(g.seed.wrapping_add(g.act_num.wrapping_mul(100) as i64));
    abstract_dungeon::generate_map(g);
    // :40 CardCrawlGame.music.changeBGM(id): a new `MainMusic("TheCity")`, whose `getSong` picks
    // the track with `AbstractDungeon.miscRng.random(1)` (J:audio/MainMusic.java:56-62): a
    // cosmetic choice on a logic stream, ported as a bare draw (notes/design.md "M3 as built").
    rng!(g, MiscRng.random(1), site!("MainMusic#getSong"));
    // :41-42 currMapNode = new MapRoomNode(0, -1) with a new EmptyRoom (phase COMPLETE, so the
    // map's row-0 click is allowed, J:map/MapRoomNode.java:282): the previous act's room object
    // (the boss chest's) goes, with its monster group (none).
    g.mons.leave_room();
    g.curr_map_node = (0, -1);
    g.room = Room::empty_room();
}

/// `initializeLevelSpecificChances()` (:63-82).
pub fn initialize_level_specific_chances(g: &mut Game) {
    g.chances = level_specific_chances(g.ascension_level);
}

/// The values `initializeLevelSpecificChances()` sets (:63-82): Exordium's, but
/// `cardUpgradedChance` 0.25, or 0.125 from A12.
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
        card_upgraded: if ascension >= 12 { 0.125 } else { 0.25 },
    }
}

/// `generateMonsters()` (:84-89): two weak encounters, then the strong ones, then the elites.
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

/// `generateWeakEnemies(count)` (:91-101): Spheric Guardian, Chosen, Shell Parasite, 3 Byrds and
/// 2 Thieves at 2 each (the generated raw list, [`ActMonsterLists`]), normalised, then
/// `populateMonsterList(monsters, count, false)`.
pub fn generate_weak_enemies(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, ActMonsterLists::get(ACT).weak);
    abstract_dungeon::populate_monster_list(g, &monsters, count, false);
}

/// `generateStrongEnemies(count)` (:103-117): the eight strong encounters at their weights,
/// normalised, `populateFirstStrongEnemy(monsters, generateExclusions())`, then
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

/// `generateElites(count)` (:119-127): Gremlin Leader, Slavers, Book of Stabbing at 1 each,
/// normalised, `populateMonsterList(monsters, count, true)`. Also the mid-act refill
/// (J:dungeons/AbstractDungeon.java:1804, 1990).
pub fn generate_elites(g: &mut Game, count: i32) {
    let monsters = abstract_dungeon::monster_pool(g, ActMonsterLists::get(ACT).elites);
    abstract_dungeon::populate_monster_list(g, &monsters, count, true);
}

/// `generateExclusions()` (:129-145): the strong encounters the last `monsterList` entry rules
/// out ([`content::the_city_exclusions`]). Java's `monsterList.get(monsterList.size() - 1)`
/// throws on an empty list (an unreachable mid-act refill; DESIGN §7.8): the episode stops there
/// (`None`).
pub fn generate_exclusions(g: &mut Game) -> Option<&'static [EncounterId]> {
    match g.monster_list.last() {
        Some(&last) => Some(content::the_city_exclusions(last)),
        None => {
            crate::content_missing(
                g,
                "TheCity.generateExclusions on an empty monsterList (Java throws IndexOutOfBoundsException)",
            );
            None
        }
    }
}

/// `initializeBoss()` (:147-177): under the pinned profile every boss is seen
/// (`UnlockTracker.isBossSeen` of CHAMP, AUTOMATON and COLLECTOR), so the list is Automaton,
/// Collector, Champ, then `Collections.shuffle(bossList, new java.util.Random(monsterRng.
/// randomLong()))`. The daily-run branch draws the same; the one-boss and empty branches are
/// unreachable.
pub fn initialize_boss(g: &mut Game) {
    g.boss_list.clear();
    g.boss_list.push(EncounterId::Automaton);
    g.boss_list.push(EncounterId::Collector);
    g.boss_list.push(EncounterId::Champ);
    let seed = rng!(g, MonsterRng.random_long(), site!("TheCity#initializeBoss"));
    let mut r = crate::rng::JavaUtilRandom::new(seed);
    crate::rng::java_shuffle(&mut g.boss_list, &mut r);
}

/// `initializeEventList()` (:179-194). Knowing Skull and The Joust, TheCity's own one-time
/// events, are in `specialOneTimeEventList` (J:dungeons/AbstractDungeon.java:1442-1460).
pub fn initialize_event_list(g: &mut Game) {
    g.event_list.push(EventId::Addict); // "Addict"
    g.event_list.push(EventId::BackToBasics); // "Back to Basics"
    g.event_list.push(EventId::Beggar); // "Beggar"
    g.event_list.push(EventId::Colosseum); // "Colosseum"
    g.event_list.push(EventId::CursedTome); // "Cursed Tome"
    g.event_list.push(EventId::DrugDealer); // "Drug Dealer"
    g.event_list.push(EventId::ForgottenAltar); // "Forgotten Altar"
    g.event_list.push(EventId::Ghosts); // "Ghosts"
    g.event_list.push(EventId::MaskedBandits); // "Masked Bandits"
    g.event_list.push(EventId::Nest); // "Nest"
    g.event_list.push(EventId::TheLibrary); // "The Library"
    g.event_list.push(EventId::TheMausoleum); // "The Mausoleum"
    g.event_list.push(EventId::Vampires); // "Vampires"
}

/// `initializeShrineList()` (:206-214): Exordium's six shrines in another order.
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
    //! Java-cited (J:dungeons/TheCity.java:28-214, AbstractDungeon.java:244-290, 1104-1143,
    //! 2683-2732; core/CardCrawlGame.java:691-708): the constructor against the generated tables,
    //! the shared constructor's resets, the transition's draws and the O9 points. The jar golden
    //! (`tests/it/dungeon.rs`, `the_city.jsonl`) is the authority on the whole state.

    use super::*;
    use crate::content::{ContentMask, Family};
    use crate::dungeons::build_acts_through;
    use crate::game::EngineError;
    use crate::generated::enums::CurrentScreen;
    use crate::generated::lists::ACTS;
    use crate::rng::Stream;
    use crate::rooms::RoomClass;

    fn city(seed: i64, ascension: i32, mask: Option<&ContentMask>) -> Game {
        let mut g = Game::new_run(seed, ascension, mask);
        build_acts_through(&mut g, 2);
        g
    }

    /// The literal lists and chances are the generated tables' (`cargo xtask gen-data` recorded
    /// them from the same constructor); A12 halves `cardUpgradedChance` (:77-81).
    #[test]
    fn lists_and_chances_match_the_generated_tables() {
        let act = &ACTS[1];
        assert_eq!(act.dungeon_id, ID);
        for asc in [0, 11, 12, 20] {
            let g = city(7, asc, None);
            assert_eq!(g.error, None);
            assert_eq!(g.act_num, 2);
            assert_eq!(g.event_list, act.events);
            assert_eq!(g.shrine_list, act.shrines);
            let c = act.chances;
            assert_eq!(g.chances.shop_room.to_bits(), c.shop_room_chance.to_bits());
            assert_eq!(g.chances.rest_room.to_bits(), c.rest_room_chance.to_bits());
            assert_eq!(
                g.chances.event_room.to_bits(),
                c.event_room_chance.to_bits()
            );
            assert_eq!(
                g.chances.elite_room.to_bits(),
                c.elite_room_chance.to_bits()
            );
            assert_eq!(
                g.chances.treasure_room.to_bits(),
                c.treasure_room_chance.to_bits()
            );
            assert_eq!(
                g.chances.colorless_rare.to_bits(),
                c.colorless_rare_chance.to_bits()
            );
            assert_eq!(g.chances.small_chest, c.small_chest_chance);
            assert_eq!(g.chances.medium_chest, c.medium_chest_chance);
            assert_eq!(g.chances.large_chest, c.large_chest_chance);
            assert_eq!(g.chances.common_relic, c.common_relic_chance);
            assert_eq!(g.chances.uncommon_relic, c.uncommon_relic_chance);
            assert_eq!(g.chances.rare_relic, c.rare_relic_chance);
            // The generated table was recorded at the profile's level 0.
            let want = if asc >= 12 { 0.125f32 } else { 0.25 };
            assert_eq!(g.chances.card_upgraded.to_bits(), want.to_bits(), "A{asc}");
            if asc == 0 {
                assert_eq!(
                    g.chances.card_upgraded.to_bits(),
                    c.card_upgraded_chance.to_bits()
                );
            }
            assert_eq!(g.chances, LevelChances::for_act(2, asc));
            let mut bosses = g.boss_list.clone();
            bosses.sort_by_key(|b| b.index());
            let mut want = act.bosses_unshuffled.to_vec();
            want.sort_by_key(|b| b.index());
            assert_eq!(bosses, want);
            assert_eq!(g.boss_key, Some(g.boss_list[0]));
            // 2 weak + 1 first strong + 12 strong; 10 elites.
            assert_eq!(g.monster_list.len(), 15);
            assert_eq!(g.elite_monster_list.len(), 10);
            // :41-42 the act's first node; AbstractDungeon :281-282 the map screen up.
            assert_eq!(g.curr_map_node, (0, -1));
            assert_eq!(g.room.class, RoomClass::EmptyRoom);
            assert!(!g.first_room_chosen);
            assert_eq!(g.ui.screen, CurrentScreen::Map);
            assert!(g.ui.is_screen_up);
            assert!(
                !g.ui.map_screen.dismissable,
                "open(true): the opening scroll"
            );
        }
    }

    /// The constructor's draws: `monsterRng` for the lists and the boss shuffle, `mapRng` anew
    /// (`seed + actNum * 100`, an int product: `i64::MAX` wraps), one `miscRng.random(1)` for the
    /// music (:40); no relicRng (TheCity builds no relic pool) and no cardRng snap from 0
    /// (`dungeonTransitionSetup` snaps only a counter in 1..250).
    #[test]
    fn the_constructors_draws() {
        let ex = Game::new_run(11, 0, None);
        let g = city(11, 0, None);
        let d = |s: Stream| g.rng.get(s).counter - ex.rng.get(s).counter;
        assert!(d(Stream::MonsterRng) > 2 + 1 + 12 + 10);
        assert_eq!(d(Stream::MiscRng), 1);
        assert_eq!(d(Stream::RelicRng), 0);
        assert_eq!(g.rng.get(Stream::CardRng).counter, 0);
        for s in [
            Stream::EventRng,
            Stream::MerchantRng,
            Stream::TreasureRng,
            Stream::PotionRng,
            Stream::MonsterHpRng,
            Stream::AiRng,
            Stream::ShuffleRng,
            Stream::CardRandomRng,
        ] {
            assert_eq!(d(s), 0, "{s:?}");
        }
        // The map is `generateMap` on `new Random(seed + 2 * 100)` with the act's chances.
        let mut h = city(11, 0, None);
        let want = h.map.clone();
        h.rng.map = StsRandom::new(11 + 200);
        abstract_dungeon::generate_map(&mut h);
        assert_eq!(h.map, want);
        let big = city(i64::MAX, 20, None);
        assert_eq!(big.error, None);
        assert_ne!(big.map, Game::new_run(i64::MAX, 20, None).map);
    }

    /// `dungeonTransitionSetup` at the transition (J:dungeons/AbstractDungeon.java:2683-2732): a
    /// cardRng counter in 1..250 snaps to 250, the path and the `?` chances reset, the potion
    /// mod is 0, A0 heals to full and A5 three quarters of the missing HP; no starter deck
    /// again on a played run's floor (:271-273).
    #[test]
    fn the_transition_setup_runs_first() {
        let mut g = Game::new_run(5, 0, None);
        g.rng.card.counter = 37;
        g.path_x.push(3);
        g.path_y.push(0);
        g.event_chances.monster = 0.4;
        g.rng.blizzard_potion_mod = 20;
        g.player.c.hp = 30;
        let deck = g.player.master_deck.len();
        build_acts_through(&mut g, 2);
        assert_eq!(g.rng.card.counter, 250);
        assert!(g.path_x.is_empty() && g.path_y.is_empty());
        assert_eq!(g.event_chances.monster, 0.1);
        assert_eq!(g.event_chances.elite, 0.0);
        assert_eq!(g.rng.blizzard_potion_mod, 0);
        assert_eq!(g.player.c.hp, g.player.c.max_hp);
        assert_eq!(g.player.master_deck.len(), deck);
        assert_eq!(g.floor_num, 17);
        let mut g = Game::new_run(5, 5, None);
        g.player.c.hp = 40;
        build_acts_through(&mut g, 2);
        // round((80 - 40) * 0.75F) = 30
        assert_eq!(g.player.c.hp, 70);
    }

    /// `populateMonsterList`'s repeat rules and TheCity's exclusions hold on the rolled lists
    /// (J:dungeons/AbstractDungeon.java:1104-1143, TheCity.java:129-145): the weak entries from
    /// the weak pool, the rest from the strong pool, no entry equal to the previous one nor
    /// (hallway) the one before it, the first strong one outside the last weak one's exclusions.
    #[test]
    fn rolled_lists_obey_the_repeat_and_exclusion_rules() {
        let lists = ActMonsterLists::get(ACT);
        let in_pool = |p: &[crate::generated::lists::Weighted], e: EncounterId| {
            p.iter().any(|w| w.encounter == e)
        };
        for seed in 1..=200 {
            let g = city(seed, 0, None);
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
            assert!(!content::the_city_exclusions(m[1]).contains(&m[2]));
            let e = &g.elite_monster_list;
            for i in 1..e.len() {
                assert_ne!(e[i], e[i - 1], "seed {seed}");
                assert!(in_pool(lists.elites, e[i]));
            }
        }
    }

    /// The mid-act refills dispatch to TheCity's generators (J:dungeons/AbstractDungeon.java:
    /// 1978-1996): an empty elite list is regenerated with ten of TheCity's elites; an empty
    /// monster list makes `generateExclusions` throw in Java, so the engine stops there.
    #[test]
    fn room_creation_refills_from_the_citys_lists() {
        let mut g = city(9, 0, None);
        g.elite_monster_list.clear();
        crate::dungeons::generate_elites(&mut g, 10);
        assert_eq!(g.error, None);
        assert_eq!(g.elite_monster_list.len(), 10);
        let elites = ActMonsterLists::get(ACT).elites;
        for e in &g.elite_monster_list {
            assert!(elites.iter().any(|w| w.encounter == *e));
        }
        let mut g = city(9, 0, None);
        g.monster_list.clear();
        crate::dungeons::generate_strong_enemies(&mut g, 12);
        assert!(matches!(g.error, Some(EngineError::Unimplemented(_))));
    }

    /// O9 (DESIGN §7.8): a mask that closes Act 2 stops the episode at TheCity's constructor
    /// (UNIMPLEMENTED, nothing of it built; while TheCity's hallway encounters are unported the
    /// implemented mask is one); a mask that leaves it open rolls its lists from the allowed
    /// encounters only and filters its event, shrine and boss lists.
    #[test]
    fn the_mask_closes_or_filters_the_act() {
        let mut m = ContentMask::all();
        for w in ActMonsterLists::get(ACT).weak {
            m.set(Family::Encounters, w.encounter.index(), false);
        }
        assert!(m.act_closed(1).is_none());
        assert!(m.act_closed(2).is_some());
        let g = city(3, 0, Some(&m));
        assert_eq!(
            g.error,
            Some(EngineError::Unimplemented(
                "masked bitset closes act 2 (DESIGN §7.8: UNIMPLEMENTED ActLists)"
            ))
        );
        assert_eq!(g.act_num, 1, "the constructor did not run");
        let mut m = ContentMask::all();
        for e in [
            EncounterId::Byrds3,
            EncounterId::Snecko,
            EncounterId::Slavers,
            EncounterId::Champ,
        ] {
            m.set(Family::Encounters, e.index(), false);
        }
        m.set(Family::Events, EventId::Vampires.index(), false);
        m.set(Family::Events, EventId::WheelOfChange.index(), false);
        for seed in 1..=30 {
            let g = city(seed, 0, Some(&m));
            assert_eq!(g.error, None);
            assert_eq!(g.monster_list.len(), 15);
            for e in g
                .monster_list
                .iter()
                .chain(&g.elite_monster_list)
                .chain(&g.boss_list)
            {
                assert!(m.encounter(*e), "seed {seed}: {e:?}");
            }
            assert_eq!(g.boss_list.len(), 2);
            assert_eq!(g.boss_key, Some(g.boss_list[0]));
            assert!(!g.event_list.contains(&EventId::Vampires));
            assert!(!g.shrine_list.contains(&EventId::WheelOfChange));
        }
    }
}
