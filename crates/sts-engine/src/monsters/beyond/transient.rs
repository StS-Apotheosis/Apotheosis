//! Java: com/megacrit/cardcrawl/monsters/beyond/Transient.java (M5, "Transient").
//!
//! The A2 damage and the A17 Fading are ported literally and verified by lockstep at A0 and A20
//! (the spec's `ascension`). Its death is FadingPower's (`powers::fading_power`): a
//! SuicideAction in its own turn once its Fading reaches 1 (DESIGN Appendix A: a death during the
//! monster turn).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{fading_power, shifting_power};

/// `Transient`.
pub struct Transient;

/// The generated id the class registers under (`MonsterId::Transient`).
pub const ID: MonsterId = MonsterId::Transient;

crate::java_fields! {
    /// J:monsters/beyond/Transient.java:27, 31
    pub struct Fields {
        count: i32 = "count",
        starting_death_dmg: i32 = "startingDeathDmg",
    }
}

/// `ATTACK` (:32).
pub const ATTACK: i8 = 1;

/// `INCREMENT_DMG` (:29): each attack's damage over the one before.
const INCREMENT_DMG: i32 = 10;

const LEAF_ATTACK: usize = 0;

/// `new Transient()` (:34-55); the monster joins the current group at offset `(0, 20)`. 999 HP
/// from `super(…)`, no `setHp` (no `monsterHpRng` draw); `gold = 1` (a monster's gold is never
/// read); `count`'s initialiser (0) runs after `super(…)`. Seven damage infos,
/// `startingDeathDmg` + 0, 10, …, 60: the `count`-th attack uses the `count`-th.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Transient(Fields {
        count: 0,
        starting_death_dmg: 0,
    });
    g.mons.push_new(r, ID, 999, 0.0, ai);
    // loadAnimation, MathUtils.random() animation time, dialogX/Y: cosmetic
    g.mons.get_mut(r).c.gold = 1;
    let start = if g.ascension_level >= 2 { 40 } else { 30 };
    Transient::f_mut(g, r).starting_death_dmg = start;
    let mo = g.mons.get_mut(r);
    for k in 0..7 {
        mo.damage.push(DamageInfo::normal(
            Some(Creature::Monster(r)),
            start + k * INCREMENT_DMG,
        ));
    }
    r
}

impl MonsterClass for Transient {
    /// Everything the class creates (FadingPower and what it queues, ShiftingPower,
    /// ApplyPowerAction, ChangeStateAction, DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("ATTACK", ATTACK)];

    /// The A0 `getMove` leaves (:106-108): always ATTACK.
    const AI_LEAVES: &'static [&'static str] = &["attack"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll, no
    /// draw); every later move is `takeTurn`'s own set, with `count` raised first, and its Fading
    /// ends it after the last turn: [`Transient::script_after`]. No trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the set of `takeTurn()` (:76-77): `count++`, then ATTACK
    /// for `startingDeathDmg + count * 10`, without a roll. The turn that finds Fading at 1 is
    /// the last: the power's `duringTurn`, right after `takeTurn`, queues the `SuicideAction`
    /// (J:powers/FadingPower.java:37-45; the game still sets the move, on a monster about to
    /// die), so that move has no successor. The power's amount is on screen.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        let fading = get_power(g, Creature::Monster(m), fading_power::ID);
        if a.next_move != ATTACK || fading.is_some_and(|p| g.powers[p].amount == 1) {
            return;
        }
        let f = Self::f_mut(g, m);
        f.count += 1;
        let dmg = f.starting_death_dmg + f.count * INCREMENT_DMG;
        abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, dmg);
    }

    /// `usePreBattleAction()` (:58-66): Fading 5 (6 from A17), then Shifting, each through the
    /// three-argument ApplyPowerAction.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let turns = if g.ascension_level >= 17 { 6 } else { 5 };
        let p = fading_power::new(me, turns);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = shifting_power::new(me);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:69-79). ATTACK: `ChangeStateAction(this, "ATTACK")`, `WaitAction(0.4F)`, a
    /// DamageAction with `damage.get(count)` (the index taken now), then `count++` and the next
    /// move set here, `setMove(1, ATTACK, startingDeathDmg + count * 10)`. No RollMoveAction
    /// (no `aiRng` draw): the move set here is the next intent.
    fn take_turn(g: &mut Game, m: MonRef) {
        if g.mons.get(m).next_move == ATTACK {
            add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            let idx = Self::f(g, m).count as usize;
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx },
            );
            add_to_bottom(g, Action::Damage(a));
            let f = Self::f_mut(g, m);
            f.count += 1;
            let dmg = f.starting_death_dmg + f.count * INCREMENT_DMG;
            abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, dmg);
        }
    }

    /// `getMove(num)` (:106-108): `setMove(1, ATTACK, startingDeathDmg + count * 10)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, LEAF_ATTACK);
        let f = Self::f(g, m);
        let dmg = f.starting_death_dmg + f.count * INCREMENT_DMG;
        abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, dmg);
    }

    /// `die()` (:100-103): `super.die()`, then the TRANSIENT achievement (profile).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    // Overrides with no logic to port:
    //   damage (:82-88): the base body, then the Hurt animation
    //   changeState (:91-97): ATTACK sets animations only
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/Transient.java:34-55; MonsterHelper.java:451-452): 999 HP
    /// without a `monsterHpRng` draw, seven damage infos 30..90 (40..100 from A2).
    #[test]
    fn encounter_and_constructor() {
        for (asc, start) in [(0, 30), (2, 40)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Transient);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let mo = &g.mons.list[0];
            assert_eq!((mo.id, mo.c.max_hp, mo.c.hp), (ID, 999, 999));
            let dmg: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
            assert_eq!(dmg, (0..7).map(|k| start + 10 * k).collect::<Vec<_>>());
            let before = g.rng.monster_hp.counter;
            new(&mut g);
            assert_eq!(g.rng.monster_hp.counter, before);
        }
    }
}
