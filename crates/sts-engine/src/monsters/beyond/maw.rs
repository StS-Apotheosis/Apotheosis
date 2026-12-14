//! Java: com/megacrit/cardcrawl/monsters/beyond/Maw.java (M5, "Maw").
//!
//! The A2 damage and the A17 Strength and Terrify amounts are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`). Public state outside its powers: `turnCount`
//! (NOMNOMNOM hits `turnCount / 2` times, shown as the intent's multiplier) and `roared`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{frail_power, strength_power, weak_power};

/// `Maw`.
pub struct Maw;

/// The generated id the class registers under (`MonsterId::Maw`).
pub const ID: MonsterId = MonsterId::Maw;

crate::java_fields! {
    /// J:monsters/beyond/Maw.java:39-48
    pub struct Fields {
        slam_dmg: i32 = "slamDmg",
        nom_dmg: i32 = "nomDmg",
        roared: bool = "roared",
        turn_count: i32 = "turnCount",
        str_up: i32 = "strUp",
        terrify_dur: i32 = "terrifyDur",
    }
}

/// `ROAR` (:41).
pub const ROAR: i8 = 2;
/// `SLAM` (:42).
pub const SLAM: i8 = 3;
/// `DROOL` (:43).
pub const DROOL: i8 = 4;
/// `NOMNOMNOM` (:44).
pub const NOMNOMNOM: i8 = 5;

const LEAF_ROAR: usize = 0;
const LEAF_NOM_ONE: usize = 1;
const LEAF_NOM_MULTI: usize = 2;
const LEAF_SLAM: usize = 3;
const LEAF_DROOL: usize = 4;

/// `new Maw(x, y)` (:50-74); the monster joins the current group. 300 HP from `super(…)`, no
/// `setHp` (no `monsterHpRng` draw); the initialisers `roared = false`, `turnCount = 1` run after
/// `super(…)`.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Maw(Fields {
        slam_dmg: 0,
        nom_dmg: 0,
        roared: false,
        turn_count: 1,
        str_up: 0,
        terrify_dur: 0,
    });
    g.mons.push_new(r, ID, 300, x, ai);
    // loadAnimation, MathUtils.random() animation time, dialogX/Y: cosmetic
    let (mut str_up, mut terrify_dur) = (3, 3);
    if g.ascension_level >= 17 {
        str_up += 2;
        terrify_dur += 2;
    }
    let (slam_dmg, nom_dmg) = if g.ascension_level >= 2 {
        (30, 5)
    } else {
        (25, 5)
    };
    let f = Maw::f_mut(g, r);
    f.str_up = str_up;
    f.terrify_dur = terrify_dur;
    f.slam_dmg = slam_dmg;
    f.nom_dmg = nom_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), slam_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), nom_dmg));
    r
}

impl MonsterClass for Maw {
    /// Everything the class creates (WeakPower, FrailPower, StrengthPower, ApplyPowerAction,
    /// DamageAction, SFXAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("ROAR", ROAR),
        ("SLAM", SLAM),
        ("DROOL", DROOL),
        ("NOMNOMNOM", NOMNOMNOM),
    ];

    /// The A0 `getMove` leaves, in source order (:118-134).
    const AI_LEAVES: &'static [&'static str] = &["roar", "nom_one", "nom_multi", "slam", "drool"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it raises `turnCount` on every path and reads `roared`, `turnCount` and `lastMove`;
    /// `takeTurn` sets `roared` on ROAR and always queues the roll: [`Maw::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): ROAR sets `roared` (:86); every move is followed by the
    /// roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == ROAR {
            Self::f_mut(g, m).roared = true;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `takeTurn()` (:77-115). ROAR: an SFXAction, a ShoutAction (display, a queue slot), Weak and
    /// Frail `terrifyDur` on the player (monster-sourced), and `roared = true` here. SLAM: the
    /// slow-attack animation and a DamageAction with `damage.get(0)`. DROOL: Strength `strUp` for
    /// itself. NOMNOMNOM: the slow-attack animation, then `turnCount / 2` times a VFXAction
    /// (BiteEffect; its unseeded `MathUtils` position is display) and a DamageAction with
    /// `damage.get(1)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            ROAR => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                let dur = Self::f(g, m).terrify_dur;
                let w = weak_power::new(Creature::Player, dur, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), w, dur);
                add_to_bottom(g, Action::ApplyPower(a));
                let fr = frail_power::new(Creature::Player, dur, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), fr, dur);
                add_to_bottom(g, Action::ApplyPower(a));
                Self::f_mut(g, m).roared = true;
            }
            SLAM => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            DROOL => {
                let up = Self::f(g, m).str_up;
                let s = strength_power::new(me, up);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), s, up);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            NOMNOMNOM => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let n = Self::f(g, m).turn_count / 2;
                for _ in 0..n {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:118-134): `turnCount++` first. ROAR until it has roared; then
    /// NOMNOMNOM below 50 unless it just nommed (one hit while `turnCount / 2 <= 1`, else
    /// `turnCount / 2` hits, multi); else SLAM unless it just slammed or nommed; else DROOL.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        Self::f_mut(g, m).turn_count += 1;
        let f = Self::f(g, m).clone();
        let slam = g.mons.get(m).damage[0].base;
        let nom = g.mons.get(m).damage[1].base;
        if !f.roared {
            cov_leaf!(g, ID, LEAF_ROAR);
            abstract_monster::set_move_named(g, m, ROAR, Intent::StrongDebuff);
        } else if num < 50 && !abstract_monster::last_move(g, m, NOMNOMNOM) {
            if f.turn_count / 2 <= 1 {
                cov_leaf!(g, ID, LEAF_NOM_ONE);
                abstract_monster::set_move_dmg(g, m, NOMNOMNOM, Intent::Attack, nom);
            } else {
                cov_leaf!(g, ID, LEAF_NOM_MULTI);
                abstract_monster::set_move(
                    g,
                    m,
                    NOMNOMNOM,
                    Intent::Attack,
                    nom,
                    f.turn_count / 2,
                    true,
                );
            }
        } else if !abstract_monster::last_move(g, m, SLAM)
            && !abstract_monster::last_move(g, m, NOMNOMNOM)
        {
            cov_leaf!(g, ID, LEAF_SLAM);
            abstract_monster::set_move_dmg(g, m, SLAM, Intent::Attack, slam);
        } else {
            cov_leaf!(g, ID, LEAF_DROOL);
            abstract_monster::set_move_named(g, m, DROOL, Intent::Buff);
        }
    }

    /// `die()` (:137-140): `super.die()`, then the MAW_DEATH sound.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/Maw.java:50-74; MonsterHelper.java:467-468): 300 HP without
    /// a `monsterHpRng` draw; the A2/A17 values.
    #[test]
    fn encounter_and_constructor() {
        for (asc, slam, up) in [(0, 25, 3), (2, 30, 3), (17, 30, 5)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Maw);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let r = g.mons.list[0].r;
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.c.max_hp, mo.c.hp), (ID, 300, 300));
            assert_eq!((mo.damage[0].base, mo.damage[1].base), (slam, 5));
            let f = Maw::f(&g, r);
            assert_eq!((f.str_up, f.terrify_dur, f.roared), (up, up, false));
            let before = g.rng.monster_hp.counter;
            new(&mut g, 0.0, 0.0);
            assert_eq!(g.rng.monster_hp.counter, before);
        }
    }

    /// :118-128: the first move is ROAR (and `turnCount` 1 -> 2); after the roar a NOMNOMNOM
    /// roll hits `turnCount / 2` times, once while that is at most 1.
    #[test]
    fn nom_hits_grow_with_the_turn_count() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Maw);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let r = new(&mut g, 0.0, 0.0);
        Maw::get_move(&mut g, r, 0);
        assert_eq!(g.mons.get(r).move_.unwrap().next_move, ROAR);
        assert_eq!(Maw::f(&g, r).turn_count, 2);
        Maw::f_mut(&mut g, r).roared = true;
        Maw::get_move(&mut g, r, 0);
        let mv = g.mons.get(r).move_.unwrap();
        assert_eq!((mv.next_move, mv.is_multi_damage), (NOMNOMNOM, false));
        Maw::f_mut(&mut g, r).turn_count = 6;
        abstract_monster::set_move_named(&mut g, r, DROOL, Intent::Buff);
        Maw::get_move(&mut g, r, 0);
        let mv = g.mons.get(r).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.multiplier, mv.is_multi_damage),
            (NOMNOMNOM, 3, true)
        );
    }
}
