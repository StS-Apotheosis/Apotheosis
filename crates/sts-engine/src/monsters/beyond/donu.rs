//! Java: com/megacrit/cardcrawl/monsters/beyond/Donu.java (M5, track MBE).
//!
//! The A4 beam damage, the A9 HP and the A19 Artifact are ported literally; A0 and A20 are
//! verified by lockstep (the spec's `ascension`). It alternates Circle of Protection (3 Strength
//! to every monster) and Beam, starting with the circle (`isAttacking` false).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster, monster_group};
use crate::powers::{artifact_power, strength_power};

/// `Donu`.
pub struct Donu;

/// The generated id the class registers under (`MonsterId::Donu`).
pub const ID: MonsterId = MonsterId::Donu;

crate::java_fields! {
    /// J:monsters/beyond/Donu.java:36-39
    pub struct Fields {
        beam_dmg: i32 = "beamDmg",
        is_attacking: bool = "isAttacking",
    }
}

/// `BEAM` (:30).
pub const BEAM: i8 = 0;
/// `CIRCLE_OF_PROTECTION` (:31).
pub const CIRCLE_OF_PROTECTION: i8 = 2;

const LEAF_BEAM: usize = 0;
const LEAF_CIRCLE: usize = 1;

/// `new Donu()` (:41-65); the monster joins the current group. `super(…, 250, …, offsetX
/// 100.0F, offsetY 20.0F)`; BOSS; one `monsterHpRng` draw (`setHp(265)` from A9, else
/// `setHp(250)`: `setHp(hp, hp)`, a draw either way); `beamDmg` 12 from A4 (else 10) and its
/// DamageInfo; `isAttacking` false.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Donu(Fields {
        beam_dmg: 0,
        is_attacking: false,
    });
    g.mons.push_new(r, ID, 250, 100.0, ai);
    // loadAnimation, the idle track's MathUtils.random() time, the mixes: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 265, 265);
    } else {
        abstract_monster::set_hp(g, r, 250, 250);
    }
    let beam = if g.ascension_level >= 4 { 12 } else { 10 };
    let f = Donu::f_mut(g, r);
    f.beam_dmg = beam;
    f.is_attacking = false;
    let me = Creature::Monster(r);
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(me), beam));
    r
}

impl MonsterClass for Donu {
    /// Everything the class creates (ArtifactPower, StrengthPower, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, RollMoveAction, SFXAction and the Wait placeholder) is
    /// ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BEAM", BEAM),
        ("CIRCLE_OF_PROTECTION", CIRCLE_OF_PROTECTION),
    ];

    /// The A0 `getMove` leaves, in source order (:120-126): Beam while `isAttacking`, else the
    /// circle (the flag flips in `takeTurn`).
    const AI_LEAVES: &'static [&'static str] = &["beam", "circle"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `isAttacking`, which `takeTurn` flips before it queues
    /// the roll: [`Donu::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): BEAM clears `isAttacking` (:105), CIRCLE_OF_PROTECTION
    /// sets it (:113); every move is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            BEAM => Self::f_mut(g, m).is_attacking = false,
            CIRCLE_OF_PROTECTION => Self::f_mut(g, m).is_attacking = true,
            _ => {}
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `changeState(stateName)` (:68-74): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:77-83): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `usePreBattleAction()` (:86-92): `ApplyPowerAction(this, this, new ArtifactPower(this,
    /// 3))` from A19, else 2 (the three-argument form: stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let n = if g.ascension_level >= 19 { 3 } else { 2 };
        let p = artifact_power::new(me, n);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:95-117). BEAM: the "ATTACK" state, a Wait, twice `damage.get(0)`, then
    /// `isAttacking` false. CIRCLE_OF_PROTECTION: over the group's list (an enhanced-for whose
    /// body only queues) a sound and `ApplyPowerAction(m, this, new StrengthPower(m, 3), 3)`
    /// for every monster, dead or not, then `isAttacking` true. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BEAM => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..2 {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
                Self::f_mut(g, m).is_attacking = false;
            }
            CIRCLE_OF_PROTECTION => {
                let mut mi = 0;
                while let Some(o) = g.mons.ref_at(mi) {
                    let cme_len = g.mons.list.len();
                    mi += 1;
                    let other = Creature::Monster(o);
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    let p = strength_power::new(other, 3);
                    let a = ApplyPowerAction::new(g, Some(other), Some(me), p, 3);
                    add_to_bottom(g, Action::ApplyPower(a));
                    crate::cme_guard!(cme_len, g.mons.list.len(), mi);
                }
                Self::f_mut(g, m).is_attacking = true;
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:120-126): Beam (`ATTACK`, `damage.get(0).base`, 2, true) while
    /// `isAttacking`, else the circle (`BUFF`).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).is_attacking {
            cov_leaf!(g, ID, LEAF_BEAM);
            let dmg = g.mons.get(m).damage[0].base;
            abstract_monster::set_move(g, m, BEAM, Intent::Attack, dmg, 2, true);
        } else {
            cov_leaf!(g, ID, LEAF_CIRCLE);
            abstract_monster::set_move_named(g, m, CIRCLE_OF_PROTECTION, Intent::Buff);
        }
    }

    /// `die()` (:129-139): `super.die()`, then once the group is basically dead the shake and
    /// rumble (display), `onBossVictoryLogic()`, the unlocks and `onFinalBossVictoryLogic()`
    /// (profile and display).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        if monster_group::are_monsters_basically_dead(g) {
            abstract_monster::on_boss_victory_logic(g, m);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Donu and Deca combat at its first decision: `(game, deca, donu)`.
    pub(crate) fn donu_and_deca(ascension: i32) -> (Game, MonRef, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(23, EncounterId::DonuAndDeca);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let (deca, donu) = (g.mons.list[0].r, g.mons.list[1].r);
        (g, deca, donu)
    }

    /// Java-cited (J:monsters/beyond/Donu.java:41-92; MonsterHelper.java:493-494): Deca then
    /// Donu; BOSS; the A4/A9/A19 values; Artifact after the pre-battle action; the first move is
    /// the circle.
    #[test]
    fn encounter_constructor_and_pre_battle() {
        for (asc, hp, beam, artifact) in [
            (0, 250, 10, 2),
            (4, 250, 12, 2),
            (9, 265, 12, 2),
            (19, 265, 12, 3),
        ] {
            let (g, deca, donu) = donu_and_deca(asc);
            assert_eq!(g.mons.get(deca).id, MonsterId::Deca);
            let mo = g.mons.get(donu);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp),
                (ID, EnemyType::Boss, hp),
                "A{asc}"
            );
            assert_eq!(mo.damage[0].base, beam);
            assert_eq!(mo.move_.unwrap().next_move, CIRCLE_OF_PROTECTION);
            let f = Donu::f(&g, donu);
            assert_eq!((f.beam_dmg, f.is_attacking), (beam, false));
            let me = Creature::Monster(donu);
            let p = g.core(me).powers[0];
            assert_eq!(
                (g.powers[p].id, g.powers[p].amount),
                (PowerId::Artifact, artifact)
            );
        }
    }

    /// :95-126: the circle gives every listed monster 3 Strength (Deca first) and flips to Beam;
    /// Beam hits twice and flips back.
    #[test]
    fn circle_then_beam() {
        let (mut g, _deca, donu) = donu_and_deca(0);
        g.mons.get_mut(donu).next_move = CIRCLE_OF_PROTECTION;
        let n = g.am.actions.len();
        Donu::take_turn(&mut g, donu);
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.utility.SFXAction",
                "actions.common.ApplyPowerAction",
                "actions.utility.SFXAction",
                "actions.common.ApplyPowerAction",
                "actions.common.RollMoveAction",
            ]
        );
        assert!(Donu::f(&g, donu).is_attacking);
        Donu::get_move(&mut g, donu, 50);
        let mv = g.mons.get(donu).move_.unwrap();
        assert_eq!(
            (
                mv.next_move,
                mv.base_damage,
                mv.multiplier,
                mv.is_multi_damage
            ),
            (BEAM, 10, 2, true)
        );
        g.mons.get_mut(donu).next_move = BEAM;
        let n = g.am.actions.len();
        Donu::take_turn(&mut g, donu);
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.common.ChangeStateAction",
                "actions.utility.WaitAction",
                "actions.common.DamageAction",
                "actions.common.DamageAction",
                "actions.common.RollMoveAction",
            ]
        );
        assert!(!Donu::f(&g, donu).is_attacking);
    }
}
