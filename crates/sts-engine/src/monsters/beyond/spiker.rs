//! Java: com/megacrit/cardcrawl/monsters/beyond/Spiker.java (M5, one of the Shapes).
//!
//! The A2 thorns and damage, the A7 HP and the A17 starting thorns are ported literally and
//! verified by lockstep at A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::thorns_power;

/// `Spiker`.
pub struct Spiker;

/// The generated id the class registers under (`MonsterId::Spiker`).
pub const ID: MonsterId = MonsterId::Spiker;

crate::java_fields! {
    /// J:monsters/beyond/Spiker.java:34-41
    pub struct Fields {
        starting_thorns: i32 = "startingThorns",
        attack_dmg: i32 = "attackDmg",
        thorns_count: i32 = "thornsCount",
    }
}

/// `ATTACK` (:35).
pub const ATTACK: i8 = 1;
/// `BUFF_THORNS` (:39).
pub const BUFF_THORNS: i8 = 2;

/// `BUFF_AMT` (:40): the thorns a BUFF_THORNS adds.
const BUFF_AMT: i32 = 2;

const LEAF_ATTACK_AFTER_SIX_BUFFS: usize = 0;
const LEAF_ATTACK: usize = 1;
const LEAF_BUFF: usize = 2;

/// `new Spiker(x, y)` (:43-63); the monster joins the current group. `thornsCount`'s
/// initialiser (0) runs after `super(…)`; the other two fields have none.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Spiker(Fields {
        starting_thorns: 0,
        attack_dmg: 0,
        thorns_count: 0,
    });
    g.mons.push_new(r, ID, 56, x, ai);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 44, 60);
    } else {
        abstract_monster::set_hp(g, r, 42, 56);
    }
    let (starting_thorns, attack_dmg) = if g.ascension_level >= 2 {
        (4, 9)
    } else {
        (3, 7)
    };
    let f = Spiker::f_mut(g, r);
    f.starting_thorns = starting_thorns;
    f.attack_dmg = attack_dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), attack_dmg));
    r
}

impl MonsterClass for Spiker {
    /// Everything the class creates (ThornsPower, ApplyPowerAction, DamageAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("ATTACK", ATTACK), ("BUFF_THORNS", BUFF_THORNS)];

    /// The A0 `getMove` leaves, in source order (:91-99).
    const AI_LEAVES: &'static [&'static str] = &["attack_after_six_buffs", "attack", "buff"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `thornsCount` and `lastMove`; `takeTurn` raises
    /// `thornsCount` on BUFF_THORNS and always queues the roll: [`Spiker::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): BUFF_THORNS raises `thornsCount` (:83); every move is
    /// followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == BUFF_THORNS {
            Self::f_mut(g, m).thorns_count += 1;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:66-72): Thorns `startingThorns` (+3 from A17), through the
    /// three-argument ApplyPowerAction (the stack amount is the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let starting = Self::f(g, m).starting_thorns;
        let amt = if g.ascension_level >= 17 {
            starting + 3
        } else {
            starting
        };
        let p = thorns_power::new(me, amt);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:75-88). ATTACK: the slow-attack animation and a DamageAction with
    /// `damage.get(0)`. BUFF_THORNS: `thornsCount++` here (in takeTurn), then Thorns 2 for
    /// itself. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            ATTACK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            BUFF_THORNS => {
                Self::f_mut(g, m).thorns_count += 1;
                let p = thorns_power::new(me, BUFF_AMT);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, BUFF_AMT);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:91-99): ATTACK once it has buffed more than five times; else ATTACK
    /// below 50 unless it attacked last; else BUFF_THORNS.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let base = g.mons.get(m).damage[0].base;
        if Self::f(g, m).thorns_count > 5 {
            cov_leaf!(g, ID, LEAF_ATTACK_AFTER_SIX_BUFFS);
            abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, base);
        } else if num < 50 && !abstract_monster::last_move(g, m, ATTACK) {
            cov_leaf!(g, ID, LEAF_ATTACK);
            abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, base);
        } else {
            cov_leaf!(g, ID, LEAF_BUFF);
            abstract_monster::set_move_named(g, m, BUFF_THORNS, Intent::Buff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/Spiker.java:43-63): the A2/A7 values.
    #[test]
    fn constructor() {
        for (asc, hp, thorns, dmg) in [(0, 42..=56, 3, 7), (2, 42..=56, 4, 9), (7, 44..=60, 4, 9)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let r = new(&mut g, 0.0, 0.0);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.c.hp, mo.c.max_hp);
            assert_eq!(mo.damage[0].base, dmg);
            let f = Spiker::f(&g, r);
            assert_eq!(
                (f.starting_thorns, f.attack_dmg, f.thorns_count),
                (thorns, dmg, 0)
            );
        }
    }

    /// :92-93: after six BUFF_THORNS it always attacks, whatever the roll and the last move.
    #[test]
    fn attacks_after_six_buffs() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let r = new(&mut g, 0.0, 0.0);
        Spiker::f_mut(&mut g, r).thorns_count = 6;
        abstract_monster::set_move_dmg(&mut g, r, ATTACK, Intent::Attack, 7);
        Spiker::get_move(&mut g, r, 99);
        assert_eq!(g.mons.get(r).move_.unwrap().next_move, ATTACK);
        Spiker::f_mut(&mut g, r).thorns_count = 5;
        Spiker::get_move(&mut g, r, 10);
        assert_eq!(g.mons.get(r).move_.unwrap().next_move, BUFF_THORNS);
    }
}
