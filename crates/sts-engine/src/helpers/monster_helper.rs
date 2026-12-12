//! Java: com/megacrit/cardcrawl/helpers/MonsterHelper.java — `getEncounter(key)` and the group
//! helpers it calls, for the 14 encounter keys of M1 (`presets::M1_TARGET`), M2's Looter,
//! Gremlin Gang, Large Slime and Exordium Thugs, the Exordium elites and the Exordium bosses, and
//! M5's: every key TheCity and TheBeyond list or their events build (the scaffold pass, S0;
//! the first slice ported Book of Stabbing, Gremlin Leader and the Slavers), and Act 4's (`Shield
//! and Spear`, `The Heart`; A4-M). The keys no list or event names (`4 Byrds`, `Flame Bruiser 1
//! Orb`, `Flame Bruiser 2 Orb`, `Snecko and Mystics`, `Mysterious Sphere`: the event of that name
//! builds `2 Orb Walkers`) have no port. An encounter is implemented when every monster class it can
//! construct is (M1 plan Decision 1), the classes a split or a summon spawns included; until
//! then [`get_encounter`] stops before constructing it, so M5's keys, built from the scaffold's
//! stubs, are unreachable until their classes are `PORTED`.

use crate::cov;
use crate::coverage::Cov;
use crate::game::Game;
use crate::generated::ids::{EncounterId, EventId, MonsterId};
use crate::monsters;
use crate::monsters::MonRef;
use crate::monsters::beyond::{
    awakened_one, darkling, deca, donu, exploder, giant_head, maw, nemesis, orb_walker,
    reptomancer, repulsor, snake_dagger, spiker, spire_growth, time_eater, transient,
    writhing_mass,
};
use crate::monsters::city::{
    bandit_bear, bandit_leader, bandit_pointy, book_of_stabbing, bronze_automaton, byrd, centurion,
    champ, chosen, gremlin_leader, healer, mugger, shelled_parasite, snake_plant, snecko,
    spheric_guardian, taskmaster, the_collector,
};
use crate::monsters::ending::{corrupt_heart, spire_shield, spire_spear};
use crate::monsters::exordium::{
    acid_slime_l, acid_slime_m, acid_slime_s, cultist, fungi_beast, gremlin_fat, gremlin_nob,
    gremlin_thief, gremlin_tsundere, gremlin_warrior, gremlin_wizard, hexaghost, jaw_worm,
    lagavulin, looter, louse_defensive, louse_normal, sentry, slaver_blue, slaver_red, slime_boss,
    spike_slime_l, spike_slime_m, spike_slime_s, the_guardian,
};
use crate::rng;
use crate::site;

/// Whether `bottomWildlife` (Exordium Wildlife's group) is ported (track TW, M1 plan §5 TW);
/// the encounter also needs all six candidate classes ([`encounter_classes`]).
const BOTTOM_WILDLIFE_PORTED: bool = true;

/// An event's fight whose monster classes were all ported before the event (Colosseum's second
/// fight: Taskmaster and Gremlin Nob): implemented with its event, so that registering the key
/// moves no content mask (`ContentMask::implemented`), and the masks move once, at the event's
/// `PORTED` flip. Not Java: a content gate (M1 plan Decision 1).
const WAITS_ON_EVENT: &[(EncounterId, EventId)] =
    &[(EncounterId::ColosseumNobs, EventId::Colosseum)];

/// The monster classes `getEncounter(key)` can construct for a key the engine knows, discarded
/// candidates included (Exordium Wildlife constructs all six of its candidates); `None` for a
/// key without a port.
pub fn encounter_classes(e: EncounterId) -> Option<&'static [MonsterId]> {
    use MonsterId as M;
    Some(match e {
        EncounterId::Cultist | EncounterId::Cultists3 => &[M::Cultist],
        EncounterId::JawWorm | EncounterId::JawWormHorde => &[M::JawWorm],
        EncounterId::BlueSlaver => &[M::SlaverBlue],
        EncounterId::RedSlaver => &[M::SlaverRed],
        EncounterId::ColosseumSlavers => &[M::SlaverBlue, M::SlaverRed],
        EncounterId::Louse2 | EncounterId::Louse3 => &[M::FuzzyLouseNormal, M::FuzzyLouseDefensive],
        EncounterId::FungiBeasts2 | EncounterId::TheMushroomLair => &[M::FungiBeast],
        EncounterId::SmallSlimes => &[M::SpikeSlimeS, M::AcidSlimeM, M::AcidSlimeS, M::SpikeSlimeM],
        EncounterId::LotsOfSlimes => &[M::SpikeSlimeS, M::AcidSlimeS],
        EncounterId::ExordiumWildlife => &[
            M::FungiBeast,
            M::JawWorm,
            M::FuzzyLouseNormal,
            M::FuzzyLouseDefensive,
            M::SpikeSlimeM,
            M::AcidSlimeM,
        ],
        EncounterId::Looter => &[M::Looter],
        EncounterId::GremlinGang => &[
            M::GremlinWarrior,
            M::GremlinThief,
            M::GremlinFat,
            M::GremlinTsundere,
            M::GremlinWizard,
        ],
        // The split's children are classes it constructs too.
        EncounterId::LargeSlime => &[M::AcidSlimeL, M::SpikeSlimeL, M::AcidSlimeM, M::SpikeSlimeM],
        EncounterId::ExordiumThugs => &[
            M::FuzzyLouseNormal,
            M::FuzzyLouseDefensive,
            M::SpikeSlimeM,
            M::AcidSlimeM,
            M::Cultist,
            M::SlaverRed,
            M::SlaverBlue,
            M::Looter,
        ],
        EncounterId::GremlinNob => &[M::GremlinNob],
        EncounterId::Lagavulin | EncounterId::LagavulinEvent => &[M::Lagavulin],
        EncounterId::Sentries3 => &[M::Sentry],
        EncounterId::TheGuardian => &[M::TheGuardian],
        EncounterId::Hexaghost => &[M::Hexaghost],
        // The split tree: the boss's two large slimes and their four medium ones.
        EncounterId::SlimeBoss => &[
            M::SlimeBoss,
            M::SpikeSlimeL,
            M::AcidSlimeL,
            M::SpikeSlimeM,
            M::AcidSlimeM,
        ],
        EncounterId::BookOfStabbing => &[M::BookOfStabbing],
        // `spawnGremlin`'s and Rally's pool (SummonGremlinAction) are the same five classes.
        EncounterId::GremlinLeader => &[
            M::GremlinWarrior,
            M::GremlinThief,
            M::GremlinFat,
            M::GremlinTsundere,
            M::GremlinWizard,
            M::GremlinLeader,
        ],
        EncounterId::Slavers => &[M::SlaverBlue, M::SlaverBoss, M::SlaverRed],
        // M5: TheCity's lists and events (the scaffold pass; classes in construction order).
        EncounterId::Thieves2 => &[M::Looter, M::Mugger],
        EncounterId::Byrds3 => &[M::Byrd],
        EncounterId::Chosen => &[M::Chosen],
        EncounterId::ShellParasite => &[M::ShelledParasite],
        EncounterId::SphericGuardian => &[M::SphericGuardian],
        EncounterId::CultistAndChosen => &[M::Cultist, M::Chosen],
        EncounterId::ChosenAndByrds => &[M::Byrd, M::Chosen],
        EncounterId::SentryAndSphere => &[M::Sentry, M::SphericGuardian],
        EncounterId::SnakePlant => &[M::SnakePlant],
        EncounterId::Snecko => &[M::Snecko],
        EncounterId::CenturionAndHealer => &[M::Centurion, M::Healer],
        EncounterId::ShelledParasiteAndFungi => &[M::ShelledParasite, M::FungiBeast],
        EncounterId::MaskedBandits => &[M::BanditChild, M::BanditLeader, M::BanditBear],
        EncounterId::ColosseumNobs => &[M::SlaverBoss, M::GremlinNob],
        // The bosses' summons: Bronze Orbs, Torch Heads.
        EncounterId::Automaton => &[M::BronzeAutomaton, M::BronzeOrb],
        EncounterId::Champ => &[M::Champ],
        EncounterId::Collector => &[M::TheCollector, M::TorchHead],
        // M5: TheBeyond's lists and events. Reptomancer summons more daggers.
        EncounterId::Reptomancer => &[M::Dagger, M::Reptomancer],
        EncounterId::Transient => &[M::Transient],
        EncounterId::Darklings3 => &[M::Darkling],
        EncounterId::Shapes3 | EncounterId::Shapes4 => &[M::Repulsor, M::Exploder, M::Spiker],
        EncounterId::OrbWalker | EncounterId::OrbWalkers2 => &[M::OrbWalker],
        EncounterId::SpireGrowth => &[M::Serpent],
        EncounterId::Maw => &[M::Maw],
        EncounterId::SphereAnd2Shapes => &[M::Spiker, M::Repulsor, M::Exploder, M::SphericGuardian],
        EncounterId::Nemesis => &[M::Nemesis],
        EncounterId::WrithingMass => &[M::WrithingMass],
        EncounterId::GiantHead => &[M::GiantHead],
        EncounterId::TimeEater => &[M::TimeEater],
        EncounterId::AwakenedOne => &[M::Cultist, M::AwakenedOne],
        EncounterId::DonuAndDeca => &[M::Deca, M::Donu],
        // A4-M: TheEnding's lists.
        EncounterId::ShieldAndSpear => &[M::SpireShield, M::SpireSpear],
        EncounterId::TheHeart => &[M::CorruptHeart],
        _ => return None,
    })
}

/// Whether every monster an encounter can construct is ported (M1 plan Decision 1), Exordium
/// Wildlife's discarded candidates included; Wildlife also needs `bottomWildlife` itself, and a
/// key of [`WAITS_ON_EVENT`] its event.
pub fn is_implemented(e: EncounterId) -> bool {
    let helper = e != EncounterId::ExordiumWildlife || BOTTOM_WILDLIFE_PORTED;
    let event = WAITS_ON_EVENT
        .iter()
        .all(|&(k, ev)| k != e || crate::events::is_implemented(ev));
    helper
        && event
        && encounter_classes(e).is_some_and(|cs| cs.iter().all(|&m| monsters::is_implemented(m)))
}

/// `getEncounter(key)` (:317-...; the cases cited per key): a new monster group, built into
/// `g.mons` ([`monsters::MonsterGroup::begin_group`]: the previous combat's group is replaced
/// and the combat epoch advances). Room for 7 monsters: Slime Boss's split tree ends with 7 in
/// the list (the boss, its two large slimes and their four medium ones; dead monsters stay
/// listed); M1's largest group has 5 (Lots of Slimes), Exordium Wildlife and Exordium Thugs hold
/// at most 4 while they build (a pick and three candidates), Gremlin Gang has 4, and a Large
/// Slime's split makes 3. Then [`monsters::MonsterGroup::reserve_spawns`] reserves what the
/// group's spawn tree needs past that, and the spawned monsters' own lists.
///
/// A key that is not implemented stops the episode before anything is constructed
/// (`content_missing`, DESIGN §7.8: never a substitution; an empty group stands in, as for a
/// failed refill): masked content's rolls never draw one (the lists are filtered by
/// `ContentMask::implemented`), specs refuse one, and an exact act whose content is not all
/// ported stops before its first roll, so this is the choke point behind them, as
/// `events::make_event` is for the events.
pub fn get_encounter(g: &mut Game, key: EncounterId) {
    if !is_implemented(key) {
        g.mons.begin_group(0);
        crate::content_missing(g, key.java_id());
        return;
    }
    g.mons.begin_group(7);
    match key {
        // :319-320
        EncounterId::BlueSlaver => {
            slaver_blue::new(g, 0.0, 0.0);
        }
        // :321-322
        EncounterId::Cultist => {
            cultist::new(g, 0.0, -10.0, true);
        }
        // :323-324
        EncounterId::JawWorm => {
            jaw_worm::new(g, 0.0, 25.0, false);
        }
        // :325-326
        EncounterId::Looter => {
            looter::new(g, 0.0, 0.0);
        }
        // :327-328
        EncounterId::GremlinGang => spawn_gremlins(g),
        // :329-330
        EncounterId::RedSlaver => {
            slaver_red::new(g, 0.0, 0.0);
        }
        // :331-336
        EncounterId::LargeSlime => {
            if rng!(
                g,
                MiscRng.random_boolean(),
                site!("MonsterHelper#getEncounter")
            ) {
                acid_slime_l::new(g, 0.0, 0.0);
            } else {
                spike_slime_l::new(g, 0.0, 0.0);
            }
        }
        // :337-338
        EncounterId::ExordiumThugs => bottom_humanoid(g),
        // :339-340
        EncounterId::ExordiumWildlife => bottom_wildlife(g),
        // :341-342
        EncounterId::Louse3 => {
            get_louse(g, -350.0, 25.0);
            get_louse(g, -125.0, 10.0);
            get_louse(g, 80.0, 30.0);
        }
        // :343-344
        EncounterId::Louse2 => {
            get_louse(g, -200.0, 10.0);
            get_louse(g, 80.0, 30.0);
        }
        // :345-346
        EncounterId::FungiBeasts2 => {
            fungi_beast::new(g, -400.0, 30.0);
            fungi_beast::new(g, -40.0, 20.0);
        }
        // :347-348
        EncounterId::LotsOfSlimes => spawn_many_small_slimes(g),
        // :349-350
        EncounterId::SmallSlimes => spawn_small_slimes(g),
        // :351-352
        EncounterId::GremlinNob => {
            gremlin_nob::new(g, 0.0, 0.0);
        }
        // :353-354
        EncounterId::Lagavulin => {
            lagavulin::new(g, true);
        }
        // :355-356
        EncounterId::Sentries3 => {
            sentry::new(g, -330.0, 25.0);
            sentry::new(g, -85.0, 10.0);
            sentry::new(g, 140.0, 30.0);
        }
        // :357-358
        EncounterId::LagavulinEvent => {
            lagavulin::new(g, false);
        }
        // :359-360
        EncounterId::TheMushroomLair => {
            fungi_beast::new(g, -450.0, 30.0);
            fungi_beast::new(g, -145.0, 20.0);
            fungi_beast::new(g, 180.0, 15.0);
        }
        // :361-362
        EncounterId::TheGuardian => {
            the_guardian::new(g);
        }
        // :363-364
        EncounterId::Hexaghost => {
            hexaghost::new(g);
        }
        // :365-366
        EncounterId::SlimeBoss => {
            slime_boss::new(g);
        }
        // Two mini-slice monster classes in groups of three (TheCity and TheBeyond lists): the
        // only multi-monster encounters with no other monster class. :396-397
        EncounterId::Cultists3 => {
            cultist::new(g, -465.0, -20.0, false);
            cultist::new(g, -130.0, 15.0, false);
            // new Cultist(x, y) = this(x, y, true)
            cultist::new(g, 200.0, -5.0, true);
        }
        // :430-431
        EncounterId::ColosseumSlavers => {
            slaver_blue::new(g, -270.0, 15.0);
            slaver_red::new(g, 130.0, 0.0);
        }
        // :457-460
        EncounterId::JawWormHorde => {
            jaw_worm::new(g, -490.0, -5.0, true);
            jaw_worm::new(g, -150.0, 20.0, true);
            jaw_worm::new(g, 175.0, 5.0, true);
        }
        // :412-413
        EncounterId::BookOfStabbing => {
            book_of_stabbing::new(g);
        }
        // :414-421: two `spawnGremlin`s at the leader's first two positions, then the leader.
        EncounterId::GremlinLeader => {
            let (x, y) = gremlin_leader_pos(0);
            spawn_gremlin(g, x, y);
            let (x, y) = gremlin_leader_pos(1);
            spawn_gremlin(g, x, y);
            gremlin_leader::new(g);
        }
        // :422-423
        EncounterId::Slavers => {
            slaver_blue::new(g, -385.0, -15.0);
            taskmaster::new(g, -133.0, 0.0);
            slaver_red::new(g, 125.0, -30.0);
        }
        // M5: TheCity. :369-370
        EncounterId::Thieves2 => {
            looter::new(g, -200.0, 15.0);
            mugger::new(g, 80.0, 0.0);
        }
        // :371-378
        EncounterId::Byrds3 => {
            byrd::new(g, -360.0, BYRD_Y);
            byrd::new(g, -80.0, BYRD_Y);
            byrd::new(g, 200.0, BYRD_Y);
        }
        // :388-389: `new Chosen()` (= `this(0.0F, 0.0F)`).
        EncounterId::Chosen => {
            chosen::new(g);
        }
        // :390-391: `new ShelledParasite()` (= `this(-20.0F, 10.0F)`).
        EncounterId::ShellParasite => {
            shelled_parasite::new_2(g);
        }
        // :392-393: `new SphericGuardian()` (= `this(0.0F, 0.0F)`).
        EncounterId::SphericGuardian => {
            spheric_guardian::new(g);
        }
        // :394-395
        EncounterId::CultistAndChosen => {
            cultist::new(g, -230.0, 15.0, false);
            chosen::new_2(g, 100.0, 25.0);
        }
        // :400-401
        EncounterId::ChosenAndByrds => {
            byrd::new(g, -170.0, BYRD_Y);
            chosen::new_2(g, 80.0, 0.0);
        }
        // :402-403
        EncounterId::SentryAndSphere => {
            sentry::new(g, -305.0, 30.0);
            spheric_guardian::new(g);
        }
        // :404-405
        EncounterId::SnakePlant => {
            snake_plant::new(g, -30.0, -30.0);
        }
        // :406-407: `new Snecko()` (= `this(0.0F, 0.0F)`).
        EncounterId::Snecko => {
            snecko::new(g);
        }
        // :408-409
        EncounterId::CenturionAndHealer => {
            centurion::new(g, -200.0, 15.0);
            healer::new(g, 120.0, 0.0);
        }
        // :410-411
        EncounterId::ShelledParasiteAndFungi => {
            shelled_parasite::new(g, -260.0, 15.0);
            fungi_beast::new(g, 120.0, 0.0);
        }
        // :424-427 (the Masked Bandits event's fight)
        EncounterId::MaskedBandits => {
            bandit_pointy::new(g, -320.0, 0.0);
            bandit_leader::new(g, -75.0, -6.0);
            bandit_bear::new(g, 150.0, -6.0);
        }
        // :428-429 (Colosseum's second fight)
        EncounterId::ColosseumNobs => {
            taskmaster::new(g, -270.0, 15.0);
            gremlin_nob::new(g, 130.0, 0.0);
        }
        // :432-433
        EncounterId::Automaton => {
            bronze_automaton::new(g);
        }
        // :434-435
        EncounterId::Champ => {
            champ::new(g);
        }
        // :436-437
        EncounterId::Collector => {
            the_collector::new(g);
        }
        // M5: TheBeyond. :442-450: a dagger at the second slot, the Reptomancer, a dagger at the
        // first (`Reptomancer.POSX`, `POSY`).
        EncounterId::Reptomancer => {
            snake_dagger::new(g, reptomancer::POSX[1], reptomancer::POSY[1]);
            reptomancer::new(g);
            snake_dagger::new(g, reptomancer::POSX[0], reptomancer::POSY[0]);
        }
        // :451-452
        EncounterId::Transient => {
            transient::new(g);
        }
        // :453-454
        EncounterId::Darklings3 => {
            darkling::new(g, -440.0, 10.0);
            darkling::new(g, -140.0, 30.0);
            darkling::new(g, 180.0, -5.0);
        }
        // :455-456
        EncounterId::Shapes3 => spawn_shapes(g, true),
        // :463-464
        EncounterId::OrbWalker => {
            orb_walker::new(g, -30.0, 20.0);
        }
        // :465-466
        EncounterId::SpireGrowth => {
            spire_growth::new(g);
        }
        // :467-468
        EncounterId::Maw => {
            maw::new(g, -70.0, 20.0);
        }
        // :469-470
        EncounterId::Shapes4 => spawn_shapes(g, false),
        // :471-474: two `getAncientShape`s (one `miscRng` draw each), then the sphere.
        EncounterId::SphereAnd2Shapes => {
            get_ancient_shape(g, -435.0, 10.0);
            get_ancient_shape(g, -210.0, 0.0);
            spheric_guardian::new_2(g, 110.0, 10.0);
        }
        // :475-476 (the Mysterious Sphere event's fight)
        EncounterId::OrbWalkers2 => {
            orb_walker::new(g, -250.0, 32.0);
            orb_walker::new(g, 150.0, 26.0);
        }
        // :477-478
        EncounterId::Nemesis => {
            nemesis::new(g);
        }
        // :479-480
        EncounterId::WrithingMass => {
            writhing_mass::new(g);
        }
        // :481-482
        EncounterId::GiantHead => {
            giant_head::new(g);
        }
        // :487-488
        EncounterId::TimeEater => {
            time_eater::new(g);
        }
        // :489-492
        EncounterId::AwakenedOne => {
            cultist::new(g, -590.0, 10.0, false);
            cultist::new(g, -298.0, -10.0, false);
            awakened_one::new(g, 100.0, 15.0);
        }
        // :493-494
        EncounterId::DonuAndDeca => {
            deca::new(g);
            donu::new(g);
        }
        // :497-498
        EncounterId::TheHeart => {
            corrupt_heart::new(g);
        }
        // :499-500
        EncounterId::ShieldAndSpear => {
            spire_shield::new(g);
            spire_spear::new(g);
        }
        other => unreachable!("encounter {other:?} has no port (`is_implemented` refuses it)"),
    }
    // Not Java: the lists of the monsters the group can spawn, on the reset path (DESIGN §11).
    g.mons.reserve_spawns();
    // Not Java: under Runic Dome, room for the beliefs about their moves (`crate::move_dist`).
    crate::move_dist::reserve(g);
}

/// The y of every Byrd of `3 Byrds` and `Chosen and Byrds` (:371-378, 400-401):
/// `MathUtils.random(25.0F, 70.0F)`, unseeded, so the port takes the range's start (DESIGN
/// V28: the dump leaves these encounters' monster positions out; `drawY` is never dumped).
const BYRD_Y: f32 = 25.0;

/// `getAncientShape(x, y)` (:535-544): `miscRng.random(2)` picks Spiker (0), Repulsor (1) or
/// Exploder.
fn get_ancient_shape(g: &mut Game, x: f32, y: f32) -> MonRef {
    match rng!(g, MiscRng.random(2), site!("MonsterHelper#getAncientShape")) {
        0 => spiker::new(g, x, y),
        1 => repulsor::new(g, x, y),
        _ => exploder::new(g, x, y),
    }
}

/// `getShape(key, xPos, yPos)` (:546-558), by class (the Java switches on the class's `ID`).
fn get_shape(g: &mut Game, key: MonsterId, x: f32, y: f32) -> MonRef {
    match key {
        MonsterId::Repulsor => repulsor::new(g, x, y),
        MonsterId::Spiker => spiker::new(g, x, y),
        MonsterId::Exploder => exploder::new(g, x, y),
        other => unreachable!("getShape: {other:?} is not a shape key"),
    }
}

/// The four positions of `spawnShapes`, in `retVal` order (:578-591); `3 Shapes` takes the first
/// three.
const SHAPES_AT: [(f32, f32); 4] = [(-480.0, 6.0), (-240.0, -6.0), (0.0, -12.0), (240.0, 12.0)];

/// `spawnShapes(weak)` (:560-595): the pool `[Repulsor ×2, Exploder ×2, Spiker ×2]`, then three
/// (weak) or four times `index = miscRng.random(size - 1)`, the key at `index` removed from the
/// pool and built by `getShape(key, x, y)` at the next position. The pool is an array with a
/// length (`ArrayList.remove(int)` shifts the tail left).
fn spawn_shapes(g: &mut Game, weak: bool) {
    let mut pool = [
        MonsterId::Repulsor,
        MonsterId::Repulsor,
        MonsterId::Exploder,
        MonsterId::Exploder,
        MonsterId::Spiker,
        MonsterId::Spiker,
    ];
    let mut len = pool.len();
    let n = if weak { 3 } else { 4 };
    for &(x, y) in &SHAPES_AT[..n] {
        let index = rng!(
            g,
            MiscRng.random(len as i32 - 1),
            site!("MonsterHelper#spawnShapes")
        ) as usize;
        let key = pool[index];
        pool.copy_within(index + 1..len, index);
        len -= 1;
        get_shape(g, key, x, y);
    }
}

/// `spawnGremlins()` (:666-694): the pool `[Warrior ×2, Thief ×2, Fat ×2, Tsundere, Wizard]`,
/// then four times `index = miscRng.random(size - 1)`, the key at `index` removed from the pool
/// and built by `getGremlin(key, x, y)` at the next position. The pool is an array with a length
/// (`ArrayList.remove(int)` shifts the tail left).
fn spawn_gremlins(g: &mut Game) {
    let mut pool = [
        MonsterId::GremlinWarrior,
        MonsterId::GremlinWarrior,
        MonsterId::GremlinThief,
        MonsterId::GremlinThief,
        MonsterId::GremlinFat,
        MonsterId::GremlinFat,
        MonsterId::GremlinTsundere,
        MonsterId::GremlinWizard,
    ];
    let mut len = pool.len();
    for (x, y) in [
        (-320.0, 25.0),
        (-160.0, -12.0),
        (25.0, -35.0),
        (205.0, 40.0),
    ] {
        let index = rng!(
            g,
            MiscRng.random(len as i32 - 1),
            site!("MonsterHelper#spawnGremlins")
        ) as usize;
        let key = pool[index];
        pool.copy_within(index + 1..len, index);
        len -= 1;
        get_gremlin(g, key, x, y);
    }
}

/// `spawnGremlin(x, y)` (:696-707): the pool `[Warrior ×2, Thief ×2, Fat ×2, Tsundere, Wizard]`
/// and one `miscRng.random(0, size - 1)` pick, built by `getGremlin(key, x, y)`.
fn spawn_gremlin(g: &mut Game, x: f32, y: f32) -> MonRef {
    const POOL: [MonsterId; 8] = [
        MonsterId::GremlinWarrior,
        MonsterId::GremlinWarrior,
        MonsterId::GremlinThief,
        MonsterId::GremlinThief,
        MonsterId::GremlinFat,
        MonsterId::GremlinFat,
        MonsterId::GremlinTsundere,
        MonsterId::GremlinWizard,
    ];
    let k = rng!(
        g,
        MiscRng.random_range(0, POOL.len() as i32 - 1),
        site!("MonsterHelper#spawnGremlin")
    );
    get_gremlin(g, POOL[k as usize], x, y)
}

/// `GremlinLeader.POSX[slot]`, `POSY[slot]` (J:monsters/city/GremlinLeader.java:37-38): the
/// gremlin slots' positions, read by `getEncounter` and by SummonGremlinAction (core code reads
/// the leader's constants here, the encounter factory).
pub fn gremlin_leader_pos(slot: usize) -> (f32, f32) {
    (gremlin_leader::POSX[slot], gremlin_leader::POSY[slot])
}

/// `getGremlin(key, xPos, yPos)` (:517-533), by class (the Java switches on the class's `ID`);
/// also SummonGremlinAction's builder.
pub fn get_gremlin(g: &mut Game, key: MonsterId, x: f32, y: f32) -> MonRef {
    match key {
        MonsterId::GremlinWarrior => gremlin_warrior::new(g, x, y),
        MonsterId::GremlinThief => gremlin_thief::new(g, x, y),
        MonsterId::GremlinFat => gremlin_fat::new(g, x, y),
        MonsterId::GremlinTsundere => gremlin_tsundere::new(g, x, y),
        MonsterId::GremlinWizard => gremlin_wizard::new(g, x, y),
        other => unreachable!("getGremlin: {other:?} is not a gremlin key"),
    }
}

/// `bottomHumanoid()` (:709-714): the weak wildlife pick at `(randomXOffset(-160.0F),
/// randomYOffset(20.0F))`, then the strong humanoid pick at `(randomXOffset(130.0F),
/// randomYOffset(20.0F))`, in that list order. The offsets add the unseeded, cosmetic
/// `MathUtils.random(-20.0F, 20.0F)` (:509-515): the positions here are unjittered, and the
/// canonical dump leaves this encounter's `draw_x` out (canonical_state.md §12).
fn bottom_humanoid(g: &mut Game) {
    bottom_get_weak_wildlife(g, -160.0, 20.0);
    bottom_get_strong_humanoid(g, 130.0, 20.0);
}

/// `bottomGetStrongHumanoid(x, y)` (:731-737): the three candidates are constructed in list
/// order, `new Cultist(x, y)` (= `this(x, y, true)`), `getSlaver(x, y)` (a `miscRng.randomBoolean()`
/// picks SlaverRed, else SlaverBlue; only that one is constructed) and `new Looter(x, y)`, each
/// drawing its HP on `monsterHpRng`; then `miscRng.random(0, size - 1)` picks one.
fn bottom_get_strong_humanoid(g: &mut Game, x: f32, y: f32) -> MonRef {
    let monsters = [
        cultist::new(g, x, y, true),
        get_slaver(g, x, y),
        looter::new(g, x, y),
    ];
    let i = rng!(
        g,
        MiscRng.random_range(0, monsters.len() as i32 - 1),
        site!("MonsterHelper#bottomGetStrongHumanoid")
    ) as usize;
    keep_candidate(g, &monsters, i)
}

/// `getSlaver(x, y)` (:754-756): `miscRng.randomBoolean()` picks SlaverRed, else SlaverBlue.
fn get_slaver(g: &mut Game, x: f32, y: f32) -> MonRef {
    if rng!(
        g,
        MiscRng.random_boolean(),
        site!("MonsterHelper#getSlaver")
    ) {
        slaver_red::new(g, x, y)
    } else {
        slaver_blue::new(g, x, y)
    }
}

/// `getLouse(x, y)` (:758-760): `miscRng.randomBoolean()` picks LouseNormal, else
/// LouseDefensive.
pub fn get_louse(g: &mut Game, x: f32, y: f32) -> MonRef {
    if rng!(g, MiscRng.random_boolean(), site!("MonsterHelper#getLouse")) {
        louse_normal::new(g, x, y)
    } else {
        louse_defensive::new(g, x, y)
    }
}

/// `spawnSmallSlimes()` (:597-608).
fn spawn_small_slimes(g: &mut Game) {
    if rng!(
        g,
        MiscRng.random_boolean(),
        site!("MonsterHelper#spawnSmallSlimes")
    ) {
        spike_slime_s::new(g, -230.0, 32.0, 0);
        acid_slime_m::new(g, 35.0, 8.0);
    } else {
        acid_slime_s::new(g, -230.0, 32.0, 0);
        spike_slime_m::new(g, 35.0, 8.0);
    }
}

/// The five positions of `spawnManySmallSlimes`, in `retVal` order (:619-662).
const MANY_SMALL_SLIMES_AT: [(f32, f32); 5] = [
    (-480.0, 30.0),
    (-320.0, 2.0),
    (-160.0, 32.0),
    (10.0, -12.0),
    (200.0, 9.0),
];

/// `spawnManySmallSlimes()` (:610-664): the pool `[SpikeSlime_S ×3, AcidSlime_S ×2]`, then five
/// times `index = miscRng.random(size - 1)` (the last one is `random(0)`, still a draw), the key
/// at `index` removed from the pool and constructed at the next position. The pool is an array
/// with a length (`ArrayList.remove(int)` shifts the tail left).
fn spawn_many_small_slimes(g: &mut Game) {
    let mut pool = [
        MonsterId::SpikeSlimeS,
        MonsterId::SpikeSlimeS,
        MonsterId::SpikeSlimeS,
        MonsterId::AcidSlimeS,
        MonsterId::AcidSlimeS,
    ];
    let mut len = pool.len();
    for &(x, y) in &MANY_SMALL_SLIMES_AT {
        let index = rng!(
            g,
            MiscRng.random(len as i32 - 1),
            site!("MonsterHelper#spawnManySmallSlimes")
        ) as usize;
        let key = pool[index];
        pool.copy_within(index + 1..len, index);
        len -= 1;
        if key == MonsterId::SpikeSlimeS {
            spike_slime_s::new(g, x, y, 0);
        } else {
            acid_slime_s::new(g, x, y, 0);
        }
    }
}

/// `bottomWildlife()` (:716-729). `numMonster` is the constant 2, so only the first branch runs
/// (:719-721): the strong pick at `(randomXOffset(-150.0F), randomYOffset(20.0F))`, then the weak
/// pick at `(randomXOffset(150.0F), randomYOffset(20.0F))`, in that list order. The offsets add
/// `MathUtils.random(-20.0F, 20.0F)` (:509-515), which is unseeded and cosmetic: the positions
/// here are unjittered, and the canonical dump leaves this encounter's `draw_x` out
/// (canonical_state.md §12, DESIGN V28).
fn bottom_wildlife(g: &mut Game) {
    bottom_get_strong_wildlife(g, -150.0, 20.0);
    bottom_get_weak_wildlife(g, 150.0, 20.0);
}

/// `bottomGetStrongWildlife(x, y)` (:739-744): both candidates are constructed in list order,
/// `new FungiBeast(x, y)` then `new JawWorm(x, y)` (= `this(x, y, false)`), each drawing its HP on
/// `monsterHpRng`; then `miscRng.random(0, size - 1)` picks one.
fn bottom_get_strong_wildlife(g: &mut Game, x: f32, y: f32) -> MonRef {
    let monsters = [fungi_beast::new(g, x, y), jaw_worm::new(g, x, y, false)];
    let i = rng!(
        g,
        MiscRng.random_range(0, monsters.len() as i32 - 1),
        site!("MonsterHelper#bottomGetStrongWildlife")
    ) as usize;
    cov!(g, [Cov::WildlifeStrong0, Cov::WildlifeStrong1][i]);
    keep_candidate(g, &monsters, i)
}

/// `bottomGetWeakWildlife(x, y)` (:746-752): the three candidates are constructed in list order,
/// `getLouse(x, y)` (a `miscRng.randomBoolean()`, then the louse's `monsterHpRng` draws for HP and
/// bite), `new SpikeSlime_M(x, y)` and `new AcidSlime_M(x, y)` (HP on `monsterHpRng`); then
/// `miscRng.random(0, size - 1)` picks one.
fn bottom_get_weak_wildlife(g: &mut Game, x: f32, y: f32) -> MonRef {
    let monsters = [
        get_louse(g, x, y),
        spike_slime_m::new(g, x, y),
        acid_slime_m::new(g, x, y),
    ];
    let i = rng!(
        g,
        MiscRng.random_range(0, monsters.len() as i32 - 1),
        site!("MonsterHelper#bottomGetWeakWildlife")
    ) as usize;
    cov!(
        g,
        [Cov::WildlifeWeak0, Cov::WildlifeWeak1, Cov::WildlifeWeak2][i]
    );
    keep_candidate(g, &monsters, i)
}

/// `monsters.get(i)`: the picked candidate stays in the group; Java drops the other objects, and
/// here they leave the group through `discard_candidate` before the caller's next draw (M1 plan
/// Decision 4). Their spawn ordinals stay burnt.
fn keep_candidate(g: &mut Game, monsters: &[MonRef], pick: usize) -> MonRef {
    for (i, &r) in monsters.iter().enumerate() {
        if i != pick {
            g.mons.discard_candidate(r);
        }
    }
    monsters[pick]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::M1_TARGET;

    /// Every M1 key has its classes listed, and each list names only monster classes whose
    /// module the engine has.
    #[test]
    fn every_m1_key_lists_its_classes() {
        for &e in M1_TARGET {
            let cs = encounter_classes(e).unwrap_or_else(|| panic!("{e:?}"));
            assert!(!cs.is_empty());
            for &m in cs {
                assert!(
                    [MonsterId::Cultist, MonsterId::JawWorm].contains(&m)
                        || crate::presets::M1_NEW_MONSTERS.contains(&m),
                    "{e:?}: {m:?}"
                );
            }
        }
        assert_eq!(encounter_classes(EncounterId::MysteriousSphere), None);
        assert!(!is_implemented(EncounterId::MysteriousSphere));
    }

    /// Every monster `get_encounter` builds for an implemented key (M1's and M2's) is a class
    /// `encounter_classes` lists (the table Decision 1's rule reads), over seeds that reach both
    /// sides of each `miscRng` choice. Only implemented keys can be built, so each track's
    /// `PORTED` flip brings its keys in.
    #[test]
    fn built_classes_are_listed() {
        use crate::spec::{CombatSpec, SpecRoom, start_combat};
        use crate::trace::TraceOpts;
        for e in EncounterId::ALL {
            if !is_implemented(e) {
                continue;
            }
            let listed = encounter_classes(e).unwrap();
            for seed in 0..32 {
                let mut spec = CombatSpec::ironclad_starter(seed, e);
                spec.room = SpecRoom::of_encounter(e);
                let g = start_combat(&spec, TraceOpts::NONE).unwrap();
                assert!(!g.mons.list.is_empty());
                for m in &g.mons.list {
                    assert!(listed.contains(&m.id), "{e:?}, seed {seed}: {:?}", m.id);
                }
            }
        }
    }

    /// Decision 1: an encounter is implemented iff all its classes are (and Wildlife's helper),
    /// over every key with a port.
    #[test]
    fn implemented_iff_every_class_is() {
        for e in EncounterId::ALL {
            let Some(cs) = encounter_classes(e) else {
                assert!(!is_implemented(e), "{e:?}");
                continue;
            };
            let all = cs.iter().all(|&m| monsters::is_implemented(m));
            let event = WAITS_ON_EVENT
                .iter()
                .all(|&(k, ev)| k != e || crate::events::is_implemented(ev));
            let want =
                all && event && (e != EncounterId::ExordiumWildlife || BOTTOM_WILDLIFE_PORTED);
            assert_eq!(is_implemented(e), want, "{e:?}");
        }
        for e in [
            EncounterId::Cultist,
            EncounterId::JawWorm,
            EncounterId::Cultists3,
            EncounterId::JawWormHorde,
            // T5
            EncounterId::Looter,
            EncounterId::GremlinGang,
            EncounterId::LargeSlime,
            EncounterId::ExordiumThugs,
            // W3B
            EncounterId::TheGuardian,
            EncounterId::Hexaghost,
            EncounterId::SlimeBoss,
            // M5's first slice
            EncounterId::BookOfStabbing,
            EncounterId::GremlinLeader,
            EncounterId::Slavers,
        ] {
            assert!(is_implemented(e), "{e:?}");
        }
    }

    /// M5's keys (the scaffold pass): every encounter TheCity and TheBeyond list (their weak,
    /// strong, elite and boss lists, `generated::lists::ACTS`) and every fight their events
    /// build (Colosseum, Masked Bandits, Mysterious Sphere's `2 Orb Walkers`) has its classes
    /// listed, each a class of `monster_classes!`; the keys nothing names and Act 4's have none.
    /// A key is built only once implemented: an unported one stops the episode (`content_missing`)
    /// before any constructor runs, with an empty group (the stubs' constructors are `todo!`).
    #[test]
    fn m5_keys_are_listed_and_stop_until_ported() {
        use crate::generated::lists::ACTS;
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        let mut keys: Vec<EncounterId> = vec![
            EncounterId::ColosseumSlavers,
            EncounterId::ColosseumNobs,
            EncounterId::MaskedBandits,
            EncounterId::OrbWalkers2,
        ];
        for act in &ACTS[1..3] {
            for call in act.monster_list_calls {
                keys.extend(call.raw.iter().map(|w| w.encounter));
            }
            keys.extend_from_slice(act.bosses_unshuffled);
        }
        keys.sort_by_key(|e| e.index());
        keys.dedup();
        assert_eq!(keys.len(), 39, "{keys:?}");
        for &e in &keys {
            let cs = encounter_classes(e).unwrap_or_else(|| panic!("{e:?}"));
            assert!(!cs.is_empty(), "{e:?}");
            for &m in cs {
                assert!(monsters::CLASSES.iter().any(|c| c.id == m), "{e:?}: {m:?}");
            }
        }
        for e in [
            EncounterId::Byrds4,
            EncounterId::FlameBruiser1Orb,
            EncounterId::FlameBruiser2Orb,
            EncounterId::SneckoAndMystics,
            EncounterId::MysteriousSphere,
        ] {
            assert_eq!(encounter_classes(e), None, "{e:?}");
        }
        // Colosseum's second fight waits on its event, though Taskmaster and Gremlin Nob are
        // ported.
        assert!(
            encounter_classes(EncounterId::ColosseumNobs)
                .unwrap()
                .iter()
                .all(|&m| monsters::is_implemented(m))
        );
        assert_eq!(
            is_implemented(EncounterId::ColosseumNobs),
            crate::events::is_implemented(EventId::Colosseum)
        );
        let g = start_combat(
            &CombatSpec::ironclad_starter(1, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        for &e in &keys {
            if is_implemented(e) {
                continue;
            }
            let mut h = g.clone();
            get_encounter(&mut h, e);
            assert!(
                matches!(h.error, Some(crate::game::EngineError::Unimplemented(w)) if w == e.java_id()),
                "{e:?}: {:?}",
                h.error
            );
            assert!(h.mons.list.is_empty(), "{e:?}");
        }
    }

    /// Act 4's keys (TheEnding's lists, A4-M; J:helpers/MonsterHelper.java:497-500): Shield and
    /// Spear builds Spire Shield then Spire Spear (left and right of the player, who stands at
    /// `WIDTH / 2` in this fight: J:dungeons/AbstractDungeon.java:1929-1934), the Heart itself;
    /// both are implemented, and ACTS[3] lists only them.
    #[test]
    fn act_4_groups() {
        use crate::generated::lists::ACTS;
        use crate::generated::ui_consts::WIDTH;
        use crate::spec::{CombatSpec, SpecRoom, start_combat};
        use crate::trace::TraceOpts;
        let mut keys: Vec<EncounterId> = ACTS[3]
            .fixed_elite_list
            .iter()
            .chain(ACTS[3].bosses_unshuffled)
            .copied()
            .collect();
        keys.sort_by_key(|e| e.index());
        keys.dedup();
        assert_eq!(keys, [EncounterId::ShieldAndSpear, EncounterId::TheHeart]);
        assert!(keys.iter().all(|&e| is_implemented(e)));
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::ShieldAndSpear);
        spec.room = SpecRoom::of_encounter(EncounterId::ShieldAndSpear);
        assert_eq!(spec.room, SpecRoom::Elite);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let ids: Vec<MonsterId> = g.mons.list.iter().map(|m| m.id).collect();
        assert_eq!(ids, [MonsterId::SpireShield, MonsterId::SpireSpear]);
        let px = g.player.c.draw_x;
        assert_eq!(px, WIDTH as f32 / 2.0);
        assert!(g.mons.list[0].c.draw_x < px && px < g.mons.list[1].c.draw_x);
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::TheHeart);
        spec.room = SpecRoom::of_encounter(EncounterId::TheHeart);
        assert_eq!(spec.room, SpecRoom::Boss);
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let ids: Vec<MonsterId> = g.mons.list.iter().map(|m| m.id).collect();
        assert_eq!(ids, [MonsterId::CorruptHeart]);
        assert_eq!(g.player.c.draw_x, WIDTH as f32 * 0.25);
    }

    /// The TheCity elites (J:helpers/MonsterHelper.java:412-423, :696-707): Gremlin Leader is two
    /// `spawnGremlin`s (one `miscRng` draw each) at the leader's first two slot positions, then
    /// the leader; the Slavers are Blue, Taskmaster, Red; the Book is alone.
    #[test]
    fn m5_elite_groups() {
        use crate::generated::ui_consts::{WIDTH, X_SCALE};
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        let mut kinds = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let spec = CombatSpec::ironclad_starter(seed, EncounterId::GremlinLeader);
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(g.mons.list.len(), 3);
            assert_eq!(g.mons.list[2].id, MonsterId::GremlinLeader);
            for k in 0..2 {
                let (x, _) = gremlin_leader_pos(k);
                let m = &g.mons.list[k];
                // GremlinWizard's constructor passes `x - 35.0F` (J:monsters/exordium/
                // GremlinWizard.java:38).
                let x = if m.id == MonsterId::GremlinWizard {
                    x - 35.0
                } else {
                    x
                };
                assert_eq!(m.c.draw_x, WIDTH as f32 * 0.75 + x * X_SCALE);
                kinds.insert(m.id);
            }
            let spec = CombatSpec::ironclad_starter(seed, EncounterId::BookOfStabbing);
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(g.mons.list.len(), 1);
        }
        assert_eq!(kinds.len(), 5, "{kinds:?}");
    }

    /// Large Slime builds each large slime on one side of `miscRng.randomBoolean()`; Gremlin
    /// Gang builds four gremlins, and Exordium Thugs a weak wildlife and a strong humanoid (the
    /// discarded candidates leave the list), over seeds that reach every pick.
    #[test]
    fn m2_groups() {
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        let (mut acid, mut spike) = (false, false);
        let mut thugs = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let g = start_combat(
                &CombatSpec::ironclad_starter(seed, EncounterId::LargeSlime),
                TraceOpts::NONE,
            )
            .unwrap();
            assert_eq!(g.mons.list.len(), 1);
            acid |= g.mons.list[0].id == MonsterId::AcidSlimeL;
            spike |= g.mons.list[0].id == MonsterId::SpikeSlimeL;
            let g = start_combat(
                &CombatSpec::ironclad_starter(seed, EncounterId::GremlinGang),
                TraceOpts::NONE,
            )
            .unwrap();
            assert_eq!(g.mons.list.len(), 4);
            let g = start_combat(
                &CombatSpec::ironclad_starter(seed, EncounterId::ExordiumThugs),
                TraceOpts::NONE,
            )
            .unwrap();
            assert_eq!(g.mons.list.len(), 2);
            thugs.insert(g.mons.list[1].id);
        }
        assert!(acid && spike);
        assert_eq!(
            thugs.into_iter().collect::<Vec<_>>(),
            [
                MonsterId::Cultist,
                MonsterId::Looter,
                MonsterId::SlaverBlue,
                MonsterId::SlaverRed
            ]
        );
    }
}
