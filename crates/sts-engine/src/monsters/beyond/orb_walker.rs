//! Java: com/megacrit/cardcrawl/monsters/beyond/OrbWalker.java (M5, "Orb Walker" and the
//! Mysterious Sphere event's "2 Orb Walkers").
//!
//! The A2 damage, the A7 HP and the A17 Strength Up are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_and_deck_action::MakeTempCardInDiscardAndDeckAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::generic_strength_up_power;
use crate::{cov_leaf, rng, site};

/// `OrbWalker`.
pub struct OrbWalker;

/// The generated id the class registers under (`MonsterId::OrbWalker`).
pub const ID: MonsterId = MonsterId::OrbWalker;

crate::java_fields! {
    /// J:monsters/beyond/OrbWalker.java:36-37
    pub struct Fields {
        claw_dmg: i32 = "clawDmg",
        laser_dmg: i32 = "laserDmg",
    }
}

/// `LASER` (:38).
pub const LASER: i8 = 1;
/// `CLAW` (:39).
pub const CLAW: i8 = 2;

const LEAF_CLAW: usize = 0;
const LEAF_LASER_AFTER_TWO_CLAWS: usize = 1;
const LEAF_LASER: usize = 2;
const LEAF_CLAW_AFTER_TWO_LASERS: usize = 3;

/// `new OrbWalker(x, y)` (:41-62); the monster joins the current group. Two `monsterHpRng`
/// draws: `super(…)`'s max HP argument `monsterHpRng.random(90, 96)`, then `setHp`.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(90, 96),
        site!("OrbWalker#<init>")
    );
    let ai = MonsterAi::OrbWalker(Fields {
        claw_dmg: 0,
        laser_dmg: 0,
    });
    g.mons.push_new(r, ID, max_health, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 92, 102);
    } else {
        abstract_monster::set_hp(g, r, 90, 96);
    }
    let (claw_dmg, laser_dmg) = if g.ascension_level >= 2 {
        (16, 11)
    } else {
        (15, 10)
    };
    let f = OrbWalker::f_mut(g, r);
    f.claw_dmg = claw_dmg;
    f.laser_dmg = laser_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), laser_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), claw_dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for OrbWalker {
    /// Everything the class creates (GenericStrengthUpPower, Burn through
    /// MakeTempCardInDiscardAndDeckAction, ApplyPowerAction, ChangeStateAction, DamageAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("LASER", LASER), ("CLAW", CLAW)];

    /// The A0 `getMove` leaves, in source order (:92-104).
    const AI_LEAVES: &'static [&'static str] = &[
        "claw",
        "laser_after_two_claws",
        "laser",
        "claw_after_two_lasers",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `lastTwoMoves`; `takeTurn` changes no field it reads and
    /// always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:65-71): GenericStrengthUp 3 (5 from A17) for itself, named after
    /// `MOVES[0]` (display), through the three-argument ApplyPowerAction.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let amt = if g.ascension_level >= 17 { 5 } else { 3 };
        let p = generic_strength_up_power::new(me, "MOVES[0]", amt);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:74-89). LASER: `ChangeStateAction(this, "ATTACK")`, `WaitAction(0.4F)`, a
    /// DamageAction with `damage.get(0)`, then a Burn into the discard pile and the draw pile
    /// (`MakeTempCardInDiscardAndDeckAction(new Burn())`, the template built here). CLAW: the
    /// slow-attack animation and a DamageAction with `damage.get(1)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            LASER => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                let tmpl = abstract_card::make_copy(CardId::Burn, &mut g.ids);
                let c = g.cards.push(tmpl);
                let a = MakeTempCardInDiscardAndDeckAction::new(c);
                add_to_bottom(g, Action::MakeTempCardInDiscardAndDeck(a));
            }
            CLAW => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:92-104): below 40, CLAW unless its last two moves were CLAW (then LASER);
    /// else LASER unless its last two were LASER (then CLAW).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let laser = g.mons.get(m).damage[0].base;
        let claw = g.mons.get(m).damage[1].base;
        if num < 40 {
            if !abstract_monster::last_two_moves(g, m, CLAW) {
                cov_leaf!(g, ID, LEAF_CLAW);
                abstract_monster::set_move_dmg(g, m, CLAW, Intent::Attack, claw);
            } else {
                cov_leaf!(g, ID, LEAF_LASER_AFTER_TWO_CLAWS);
                abstract_monster::set_move_dmg(g, m, LASER, Intent::AttackDebuff, laser);
            }
        } else if !abstract_monster::last_two_moves(g, m, LASER) {
            cov_leaf!(g, ID, LEAF_LASER);
            abstract_monster::set_move_dmg(g, m, LASER, Intent::AttackDebuff, laser);
        } else {
            cov_leaf!(g, ID, LEAF_CLAW_AFTER_TWO_LASERS);
            abstract_monster::set_move_dmg(g, m, CLAW, Intent::Attack, claw);
        }
    }

    // Overrides with no logic to port:
    //   damage (:107-113): the base body, then the Hit animation
    //   changeState (:116-122): ATTACK sets animations only
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/OrbWalker.java:41-62): two `monsterHpRng` draws, the second
    /// sets the HP; the A2/A7 values.
    #[test]
    fn constructor() {
        for (asc, hp, laser, claw) in [
            (0, 90..=96, 10, 15),
            (2, 90..=96, 11, 16),
            (7, 92..=102, 11, 16),
        ] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let before = g.rng.monster_hp;
            let r = new(&mut g, 0.0, 0.0);
            assert_eq!(g.rng.monster_hp.counter, before.counter + 2);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.c.hp, mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), (laser, claw));
        }
    }
}
