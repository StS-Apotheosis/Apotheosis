//! Java: com/megacrit/cardcrawl/monsters/city/SnakePlant.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 move rule are ported literally and verified by lockstep at A0
//! and A20 (the spec's `ascension`). Its Malleable (`powers::malleable_power`) is applied before
//! the first turn.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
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
use crate::powers::{frail_power, malleable_power, weak_power};

/// `SnakePlant`.
pub struct SnakePlant;

/// The generated id the class registers under (`MonsterId::SnakePlant`).
pub const ID: MonsterId = MonsterId::SnakePlant;

crate::java_fields! {
    /// J:monsters/city/SnakePlant.java:40
    pub struct Fields {
        rain_blows_dmg: i32 = "rainBlowsDmg",
    }
}

/// `CHOMPY_CHOMPS` (:35).
pub const CHOMPY_CHOMPS: i8 = 1;
/// `SPORES` (:36).
pub const SPORES: i8 = 2;

/// `CHOMPY_AMT` (:37): the hits of a Chomp.
const CHOMPY_AMT: i32 = 3;

const LEAF_LT65_SPORES_AFTER_TWO_CHOMPS: usize = 0;
const LEAF_LT65_CHOMP: usize = 1;
const LEAF_GE65_CHOMP_AFTER_SPORES: usize = 2;
const LEAF_GE65_SPORES: usize = 3;

/// `new SnakePlant(x, y)` (:42-62); the monster joins the current group. `super(…, 79, …, x,
/// y + 50.0F)`; one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::SnakePlant(Fields { rain_blows_dmg: 0 });
    g.mons.push_new(r, ID, 79, x, ai);
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 78, 82);
    } else {
        abstract_monster::set_hp(g, r, 75, 79);
    }
    let dmg = if g.ascension_level >= 2 { 8 } else { 7 };
    SnakePlant::f_mut(g, r).rain_blows_dmg = dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    r
}

/// `setMove(1, ATTACK, damage.get(0).base, 3, true)`.
fn set_chomp(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    abstract_monster::set_move(g, m, CHOMPY_CHOMPS, Intent::Attack, base, CHOMPY_AMT, true);
}

/// `setMove(MOVES[0], 2, STRONG_DEBUFF)`: the move name is display text.
fn set_spores(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, SPORES, Intent::StrongDebuff);
}

impl MonsterClass for SnakePlant {
    /// Everything the class creates (MalleablePower, FrailPower, WeakPower, ApplyPowerAction,
    /// DamageAction, ChangeStateAction, RollMoveAction, the Wait and VFX placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("CHOMPY_CHOMPS", CHOMPY_CHOMPS), ("SPORES", SPORES)];

    /// The A0 `getMove` leaves, in source order (:133-143; the A17 branch at :121-132 is not an
    /// A0 leaf).
    const AI_LEAVES: &'static [&'static str] = &[
        "lt65_spores_after_two_chomps",
        "lt65_chomp",
        "ge65_chomp_after_spores",
        "ge65_spores",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside, writes no field and reads the history (`lastTwoMoves`,
    /// `lastMove`, at A17 `lastMoveBefore`: every entry it reads was executed, since nothing
    /// sets a move of this class but the roll after its turn). `takeTurn` always queues the
    /// roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:65-67): Malleable (3) for itself, the three-argument form (stack
    /// amount = the power's 3).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = malleable_power::new(me);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `changeState(stateName)` (:70-76): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:79-85): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `takeTurn()` (:88-117). CHOMPY_CHOMPS: the "ATTACK" state, a Wait, then three times the
    /// BiteEffect VFXAction (its position from the unseeded `MathUtils.random`: display) and a
    /// DamageAction with `damage.get(0)` (its `superFast` only skips a wait FAST_MODE skips).
    /// SPORES: Frail 2 and Weak 2 on the player. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            CHOMPY_CHOMPS => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..CHOMPY_AMT {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            SPORES => {
                let p = frail_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = weak_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:120-144). Below 65 a Chomp, but Spores after two Chomps; from 65 Spores,
    /// but a Chomp right after Spores. A17: from 65 Spores only when neither of the last two
    /// moves was Spores.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if g.ascension_level >= 17 {
            if num < 65 {
                if abstract_monster::last_two_moves(g, m, CHOMPY_CHOMPS) {
                    set_spores(g, m);
                } else {
                    set_chomp(g, m);
                }
            } else if !abstract_monster::last_move(g, m, SPORES)
                && !abstract_monster::last_move_before(g, m, SPORES)
            {
                set_spores(g, m);
            } else {
                set_chomp(g, m);
            }
        } else if num < 65 {
            if abstract_monster::last_two_moves(g, m, CHOMPY_CHOMPS) {
                cov_leaf!(g, ID, LEAF_LT65_SPORES_AFTER_TWO_CHOMPS);
                set_spores(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT65_CHOMP);
                set_chomp(g, m);
            }
        } else if abstract_monster::last_move(g, m, SPORES) {
            cov_leaf!(g, ID, LEAF_GE65_CHOMP_AFTER_SPORES);
            set_chomp(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE65_SPORES);
            set_spores(g, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::has_power;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Snake Plant combat at its first decision (the pre-battle actions have run).
    fn plant(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::SnakePlant);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/SnakePlant.java:42-67): the A0/A2/A7 values; Malleable 3
    /// before the first decision.
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, hp, dmg) in [(0, 75..=79, 7), (2, 75..=79, 8), (7, 78..=82, 8)] {
            let (g, r) = plant(asc);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.damage[0].base, dmg, "A{asc}");
            let me = Creature::Monster(r);
            assert!(has_power(&g, me, PowerId::Malleable));
        }
    }

    /// :133-143 (A0) and :121-132 (A17): the two rules after a Spores.
    #[test]
    fn get_move_after_spores() {
        let (mut g, m) = plant(0);
        g.mons.get_mut(m).move_history.clear();
        SnakePlant::get_move(&mut g, m, 70);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SPORES);
        SnakePlant::get_move(&mut g, m, 70);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!((mv.next_move, mv.multiplier), (CHOMPY_CHOMPS, 3));
        SnakePlant::get_move(&mut g, m, 10);
        SnakePlant::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SPORES);
        // A17: Spores, Chomp, then 70 again: Spores was the move before the last, so a Chomp.
        let (mut g, m) = plant(17);
        g.mons.get_mut(m).move_history.clear();
        SnakePlant::get_move(&mut g, m, 70);
        SnakePlant::get_move(&mut g, m, 70);
        SnakePlant::get_move(&mut g, m, 70);
        let h = &g.mons.get(m).move_history;
        assert_eq!(h[..], [SPORES, CHOMPY_CHOMPS, CHOMPY_CHOMPS]);
    }
}
