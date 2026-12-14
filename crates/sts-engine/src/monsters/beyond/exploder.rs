//! Java: com/megacrit/cardcrawl/monsters/beyond/Exploder.java (M5, one of the Shapes).
//!
//! The A2 damage and the A7 HP are ported literally and verified by lockstep at A0 and A20 (the
//! spec's `ascension`). The explosion is ExplosivePower's (`powers::explosive_power`): a
//! SuicideAction in the Exploder's own turn, then 30 THORNS damage to the player.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::explosive_power;

/// `Exploder`.
pub struct Exploder;

/// The generated id the class registers under (`MonsterId::Exploder`).
pub const ID: MonsterId = MonsterId::Exploder;

crate::java_fields! {
    /// J:monsters/beyond/Exploder.java:28-36
    pub struct Fields {
        turn_count: i32 = "turnCount",
        attack_dmg: i32 = "attackDmg",
    }
}

/// `ATTACK` (:33).
pub const ATTACK: i8 = 1;
/// `BLOCK` (:37).
pub const BLOCK: i8 = 2;

/// `EXPLODE_BASE` (:38): the turns its Explosive counts down.
const EXPLODE_BASE: i32 = 3;

const LEAF_ATTACK: usize = 0;
const LEAF_BLOCK: usize = 1;

/// `new Exploder(x, y)` (:40-58); the monster joins the current group. `turnCount`'s
/// initialiser (0) runs after `super(…)`; `attackDmg` has none.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Exploder(Fields {
        turn_count: 0,
        attack_dmg: 0,
    });
    g.mons.push_new(r, ID, 30, x, ai);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 30, 35);
    } else {
        // :48 setHp(30, 30): one monsterHpRng draw all the same.
        abstract_monster::set_hp(g, r, 30, 30);
    }
    let attack_dmg = if g.ascension_level >= 2 { 11 } else { 9 };
    Exploder::f_mut(g, r).attack_dmg = attack_dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), attack_dmg));
    r
}

impl MonsterClass for Exploder {
    /// Everything the class creates (ExplosivePower and what it queues, ApplyPowerAction,
    /// DamageAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("ATTACK", ATTACK), ("BLOCK", BLOCK)];

    /// The A0 `getMove` leaves, in source order (:79-85).
    const AI_LEAVES: &'static [&'static str] = &["attack", "block"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `turnCount`, which `takeTurn` raises before it queues
    /// the roll. Its Explosive ends it after the third turn: [`Exploder::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): `takeTurn()` raises `turnCount` (:67), whatever the move,
    /// and queues the roll. The turn that finds Explosive at 1 is the last: the power's
    /// `duringTurn`, right after `takeTurn`, queues the `SuicideAction` (J:powers/
    /// ExplosivePower.java:42-52; the roll still runs, on a monster about to die), so that move
    /// has no successor. The power's amount is on screen.
    fn script_after(g: &mut Game, m: MonRef, _a: &crate::monsters::EnemyMoveInfo) {
        Self::f_mut(g, m).turn_count += 1;
        let fuse = get_power(g, Creature::Monster(m), explosive_power::ID);
        if fuse.is_some_and(|p| g.powers[p].amount == 1) {
            return;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:61-63): Explosive 3 for itself (the three-argument
    /// ApplyPowerAction: the stack amount is the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = explosive_power::new(me, EXPLODE_BASE);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:66-76): `turnCount++` first, whatever the move. ATTACK: the slow-attack
    /// animation and a DamageAction with `damage.get(0)`, then it falls through (no `break`) to
    /// BLOCK and `default`, which queue only the RollMoveAction (BLOCK queues no block: its
    /// intent is UNKNOWN).
    fn take_turn(g: &mut Game, m: MonRef) {
        Self::f_mut(g, m).turn_count += 1;
        if g.mons.get(m).next_move == ATTACK {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
            );
            add_to_bottom(g, Action::Damage(a));
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:79-85): ATTACK while `turnCount < 2`, then BLOCK (UNKNOWN).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).turn_count < 2 {
            cov_leaf!(g, ID, LEAF_ATTACK);
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, base);
        } else {
            cov_leaf!(g, ID, LEAF_BLOCK);
            abstract_monster::set_move_named(g, m, BLOCK, Intent::Unknown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/Exploder.java:40-58): the A2/A7 values; `setHp(30, 30)`
    /// draws `monsterHpRng` once at A0 too.
    #[test]
    fn constructor() {
        for (asc, hp, dmg) in [(0, 30..=30, 9), (2, 30..=30, 11), (7, 30..=35, 11)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let before = g.rng.monster_hp.counter;
            let r = new(&mut g, 0.0, 0.0);
            assert_eq!(g.rng.monster_hp.counter, before + 1);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.damage[0].base, dmg);
            let f = Exploder::f(&g, r);
            assert_eq!((f.turn_count, f.attack_dmg), (0, dmg));
        }
    }
}
