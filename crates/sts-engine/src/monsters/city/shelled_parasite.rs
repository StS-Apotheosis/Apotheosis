//! Java: com/megacrit/cardcrawl/monsters/city/ShelledParasite.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 first move (always Fell) are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`). Its Plated Armor's removal changes its state
//! to "ARMOR_BREAK" (J:powers/PlatedArmorPower.java:66-70), which stuns it at once.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::vampire_damage_action::VampireDamageAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{frail_power, plated_armor_power};
use crate::{rng, site};

/// `ShelledParasite`.
pub struct ShelledParasite;

/// The generated id the class registers under (`MonsterId::ShelledParasite`).
pub const ID: MonsterId = MonsterId::ShelledParasite;

crate::java_fields! {
    /// J:monsters/city/ShelledParasite.java:49-58
    pub struct Fields {
        fell_dmg: i32 = "fellDmg",
        double_strike_dmg: i32 = "doubleStrikeDmg",
        suck_dmg: i32 = "suckDmg",
        first_move: bool = "firstMove",
    }
}

/// `FELL` (:54).
pub const FELL: i8 = 1;
/// `DOUBLE_STRIKE` (:55).
pub const DOUBLE_STRIKE: i8 = 2;
/// `LIFE_SUCK` (:56).
pub const LIFE_SUCK: i8 = 3;
/// `STUNNED` (:57).
pub const STUNNED: i8 = 4;

/// The `damage` list's order (:85-87): double strike, fell, suck.
const DOUBLE_STRIKE_IDX: usize = 0;
const FELL_IDX: usize = 1;
const SUCK_IDX: usize = 2;

const LEAF_FIRST_DOUBLE_STRIKE: usize = 0;
const LEAF_FIRST_SUCK: usize = 1;
const LEAF_LT20_FELL: usize = 2;
const LEAF_LT20_REROLL_AFTER_FELL: usize = 3;
const LEAF_LT60_DOUBLE_STRIKE: usize = 4;
const LEAF_LT60_SUCK_AFTER_TWO_STRIKES: usize = 5;
const LEAF_GE60_SUCK: usize = 6;
const LEAF_GE60_DOUBLE_STRIKE_AFTER_TWO_SUCKS: usize = 7;

/// `new ShelledParasite(x, y)` (:61-88); the monster joins the current group. `super(…, 72,
/// …)`; one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:58) run after `super(...)`, before the body: `firstMove = true`;
    // the damage fields have none.
    let ai = MonsterAi::ShelledParasite(Fields {
        fell_dmg: 0,
        double_strike_dmg: 0,
        suck_dmg: 0,
        first_move: true,
    });
    g.mons.push_new(r, ID, 72, x, ai);
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale, dialogX:
    // cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 70, 75);
    } else {
        abstract_monster::set_hp(g, r, 68, 72);
    }
    let (double_strike_dmg, fell_dmg, suck_dmg) = if g.ascension_level >= 2 {
        (7, 21, 12)
    } else {
        (6, 18, 10)
    };
    let f = ShelledParasite::f_mut(g, r);
    f.double_strike_dmg = double_strike_dmg;
    f.fell_dmg = fell_dmg;
    f.suck_dmg = suck_dmg;
    let mo = g.mons.get_mut(r);
    for d in [double_strike_dmg, fell_dmg, suck_dmg] {
        mo.damage
            .push(DamageInfo::normal(Some(Creature::Monster(r)), d));
    }
    r
}

/// `new ShelledParasite()` (:90-92): `this(-20.0F, 10.0F)`.
pub fn new_2(g: &mut Game) -> MonRef {
    new(g, -20.0, 10.0)
}

/// `setMove(1, ATTACK_DEBUFF, damage.get(1).base)`.
fn set_fell(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[FELL_IDX].base;
    abstract_monster::set_move_dmg(g, m, FELL, Intent::AttackDebuff, base);
}

/// `setMove(2, ATTACK, damage.get(0).base, 2, true)`.
fn set_double_strike(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[DOUBLE_STRIKE_IDX].base;
    abstract_monster::set_move(g, m, DOUBLE_STRIKE, Intent::Attack, base, 2, true);
}

/// `setMove(3, ATTACK_BUFF, damage.get(2).base)`.
fn set_suck(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[SUCK_IDX].base;
    abstract_monster::set_move_dmg(g, m, LIFE_SUCK, Intent::AttackBuff, base);
}

impl MonsterClass for ShelledParasite {
    /// Everything the class creates (PlatedArmorPower, FrailPower, ApplyPowerAction,
    /// GainBlockAction, DamageAction, VampireDamageAction, ChangeStateAction, RollMoveAction,
    /// the hop, attack, Wait, VFX and stun-text placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("FELL", FELL),
        ("DOUBLE_STRIKE", DOUBLE_STRIKE),
        ("LIFE_SUCK", LIFE_SUCK),
        ("STUNNED", STUNNED),
    ];

    /// The A0 `getMove` leaves, in source order (:171-202; the A17 first move is not an A0
    /// leaf). The reroll after a Fell draws `aiRng.random(20, 99)` and lands on another leaf.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_double_strike",
        "first_suck",
        "lt20_fell",
        "lt20_reroll_after_fell",
        "lt60_double_strike",
        "lt60_suck_after_two_strikes",
        "ge60_suck",
        "ge60_double_strike_after_two_sucks",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws inside (the first move's
    /// `randomBoolean()`), rerolls (the helper: a second FELL running rolls again on 20-99) and
    /// reads the history and `firstMove` (written there, on every path of the first roll).
    /// `takeTurn` always queues the roll, and its STUNNED first sets FELL itself, so that the
    /// roll reads `lastMove(FELL)`: [`ShelledParasite::script_after`]. The armor break
    /// (`changeState("ARMOR_BREAK")`, when its Plated Armor is removed: STUNNED with its intent
    /// at once) is a trigger the player sees. It replaces a move that was never executed, which
    /// stays in the history: the roll after the STUNNED turn reads STUNNED and FELL above it,
    /// the next one FELL and that roll's move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): STUNNED's `takeTurn` sets FELL at once (:136: it joins the
    /// history) and the roll follows, as after every move.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == STUNNED {
            set_fell(g, m);
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:95-98): Plated Armor 14 (the three-argument form: stack amount
    /// 14), then 14 Block, at the bottom.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = plated_armor_power::new(me, 14);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(
            g,
            Action::GainBlock(GainBlockAction::new(Some(me), Some(me), 14)),
        );
    }

    /// `takeTurn()` (:101-141). FELL: the slow attack, a Wait, a DamageAction with
    /// `damage.get(1)` and Frail 2. DOUBLE_STRIKE: twice a hop, a Wait and a DamageAction with
    /// `damage.get(0)`. LIFE_SUCK: the "ATTACK" state, a Wait, the BiteEffect VFXAction (its
    /// position from the unseeded `MathUtils.random`: display) and a VampireDamageAction with
    /// `damage.get(2)`. STUNNED: `setMove(1, ATTACK_DEBUFF, damage.get(1).base)` now (it joins
    /// the move history before the roll) and the stun text. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            FELL => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: FELL_IDX },
                );
                add_to_bottom(g, Action::Damage(a));
                let p = frail_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            DOUBLE_STRIKE => {
                for _ in 0..2 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateHop));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove {
                            m,
                            idx: DOUBLE_STRIKE_IDX,
                        },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            LIFE_SUCK => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                // Java passes the monster's own `damage.get(2)` object; nothing between this
                // queueing and the hit (a state change, a Wait, a VFX) runs `applyPowers`, so the
                // action's copy holds the same values.
                let info = g.mons.get(m).damage[SUCK_IDX];
                let a = VampireDamageAction::new(Some(Creature::Player), info);
                add_to_bottom(g, Action::VampireDamage(a));
            }
            STUNNED => {
                set_fell(g, m);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:144-159): "ATTACK" plays an animation only. "ARMOR_BREAK"
    /// (the Plated Armor's removal) queues three hops with two Waits between at the bottom, then
    /// `setMove(4, STUN)` and `createIntent()` at once.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        if state_name == "ARMOR_BREAK" {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateHop));
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateHop));
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateHop));
            abstract_monster::set_move_named(g, m, STUNNED, Intent::Stun);
            abstract_monster::create_intent(g, m);
        }
    }

    /// `damage(info)` (:162-168): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:171-202). The first move: Fell at A17, else an `aiRng.randomBoolean()`
    /// between the double strike and the suck. Then by `num`: Fell below 20 (not twice; the
    /// reroll `getMove(aiRng.random(20, 99))` recurses), the double strike below 60 (not three
    /// times), else the suck (not three times).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            if g.ascension_level >= 17 {
                set_fell(g, m);
            } else if rng!(g, AiRng.random_boolean(), site!("ShelledParasite#getMove")) {
                cov_leaf!(g, ID, LEAF_FIRST_DOUBLE_STRIKE);
                set_double_strike(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_SUCK);
                set_suck(g, m);
            }
        } else if num < 20 {
            if !abstract_monster::last_move(g, m, FELL) {
                cov_leaf!(g, ID, LEAF_LT20_FELL);
                set_fell(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT20_REROLL_AFTER_FELL);
                abstract_monster::get_move_random_range(
                    g,
                    m,
                    20,
                    99,
                    site!("ShelledParasite#getMove"),
                );
            }
        } else if num < 60 {
            if !abstract_monster::last_two_moves(g, m, DOUBLE_STRIKE) {
                cov_leaf!(g, ID, LEAF_LT60_DOUBLE_STRIKE);
                set_double_strike(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT60_SUCK_AFTER_TWO_STRIKES);
                set_suck(g, m);
            }
        } else if !abstract_monster::last_two_moves(g, m, LIFE_SUCK) {
            cov_leaf!(g, ID, LEAF_GE60_SUCK);
            set_suck(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE60_DOUBLE_STRIKE_AFTER_TWO_SUCKS);
            set_double_strike(g, m);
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

    /// A Shell Parasite combat at its first decision (the pre-battle actions have run).
    fn parasite(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::ShellParasite);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/ShelledParasite.java:61-98): the A0/A2/A7 values in the
    /// `damage` order (double strike, fell, suck); Plated Armor 14 and 14 Block before the first
    /// decision; A17's first move is Fell.
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, hp, dmg) in [
            (0, 68..=72, (6, 18, 10)),
            (2, 68..=72, (7, 21, 12)),
            (7, 70..=75, (7, 21, 12)),
            (17, 70..=75, (7, 21, 12)),
        ] {
            let (g, r) = parasite(asc);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            let d = &mo.damage;
            assert_eq!((d[0].base, d[1].base, d[2].base), dmg, "A{asc}");
            assert_eq!(mo.c.block, 14);
            let me = Creature::Monster(r);
            assert!(has_power(&g, me, PowerId::PlatedArmor));
            if asc >= 17 {
                assert_eq!(mo.next_move, FELL);
            } else {
                assert!(mo.next_move == DOUBLE_STRIKE || mo.next_move == LIFE_SUCK);
            }
        }
    }

    /// :184-189: below 20 after a Fell, one `aiRng.random(20, 99)` reroll lands on the double
    /// strike or the suck.
    #[test]
    fn get_move_rerolls_after_fell() {
        let (mut g, m) = parasite(0);
        ShelledParasite::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, FELL);
        let counter = g.rng.ai.counter;
        ShelledParasite::get_move(&mut g, m, 10);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == DOUBLE_STRIKE || mv == LIFE_SUCK, "{mv}");
    }

    /// :144-159: "ARMOR_BREAK" sets STUNNED with a STUN intent at once; the stunned turn then
    /// records a Fell in the history before its roll (:135-137).
    #[test]
    fn armor_break_stuns() {
        let (mut g, m) = parasite(0);
        ShelledParasite::change_state(&mut g, m, "ARMOR_BREAK");
        let mo = g.mons.get(m);
        assert_eq!((mo.next_move, mo.intent), (STUNNED, Intent::Stun));
        assert_eq!(mo.move_history.last(), Some(&STUNNED));
        ShelledParasite::take_turn(&mut g, m);
        assert_eq!(g.mons.get(m).move_history.last(), Some(&FELL));
    }
}
