//! Java: com/megacrit/cardcrawl/monsters/beyond/Deca.java (M5, track MBE).
//!
//! The A4 beam damage, the A9 HP and the A19 Artifact and Plated Armor are ported literally; A0
//! and A20 are verified by lockstep (the spec's `ascension`). It alternates Beam (two hits and
//! two Dazed) and Square of Protection (16 Block to every monster; 3 Plated Armor from A19),
//! starting with the beam (`isAttacking` true).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster, monster_group};
use crate::powers::{artifact_power, plated_armor_power};

/// `Deca`.
pub struct Deca;

/// The generated id the class registers under (`MonsterId::Deca`).
pub const ID: MonsterId = MonsterId::Deca;

crate::java_fields! {
    /// J:monsters/beyond/Deca.java:39-42
    pub struct Fields {
        beam_dmg: i32 = "beamDmg",
        is_attacking: bool = "isAttacking",
    }
}

/// `BEAM` (:33).
pub const BEAM: i8 = 0;
/// `SQUARE_OF_PROTECTION` (:34).
pub const SQUARE_OF_PROTECTION: i8 = 2;

const LEAF_BEAM: usize = 0;
const LEAF_SQUARE: usize = 1;

/// `new Deca()` (:44-68); the monster joins the current group. `super(…, 250, …, offsetX
/// -350.0F, offsetY 30.0F)`; BOSS; one `monsterHpRng` draw (`setHp(265)` from A9, else
/// `setHp(250)`: `setHp(hp, hp)`, a draw either way); `beamDmg` 12 from A4 (else 10) and its
/// DamageInfo; `isAttacking` true.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Deca(Fields {
        beam_dmg: 0,
        is_attacking: false,
    });
    g.mons.push_new(r, ID, 250, -350.0, ai);
    // loadAnimation, the idle track's MathUtils.random() time, the mixes: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 265, 265);
    } else {
        abstract_monster::set_hp(g, r, 250, 250);
    }
    let beam = if g.ascension_level >= 4 { 12 } else { 10 };
    let f = Deca::f_mut(g, r);
    f.beam_dmg = beam;
    f.is_attacking = true;
    let me = Creature::Monster(r);
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(me), beam));
    r
}

impl MonsterClass for Deca {
    /// Everything the class creates (ArtifactPower, PlatedArmorPower, Dazed through
    /// MakeTempCardInDiscardAction, ApplyPowerAction, GainBlockAction, ChangeStateAction,
    /// DamageAction, RollMoveAction and the Wait placeholder) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BEAM", BEAM),
        ("SQUARE_OF_PROTECTION", SQUARE_OF_PROTECTION),
    ];

    /// The A0 `getMove` leaves, in source order (:131-139): Beam while `isAttacking`, else the
    /// square (the flag flips in `takeTurn`; A19's `DEFEND_BUFF` intent is the same leaf).
    const AI_LEAVES: &'static [&'static str] = &["beam", "square"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `isAttacking`, which `takeTurn` flips before it queues
    /// the roll: [`Deca::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): BEAM clears `isAttacking` (:114), SQUARE_OF_PROTECTION
    /// sets it (:124); every move is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            BEAM => Self::f_mut(g, m).is_attacking = false,
            SQUARE_OF_PROTECTION => Self::f_mut(g, m).is_attacking = true,
            _ => {}
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `changeState(stateName)` (:71-77): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:80-86): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `usePreBattleAction()` (:89-100): the music and ambiance are display;
    /// `ApplyPowerAction(this, this, new ArtifactPower(this, 3))` from A19, else 2 (the
    /// three-argument form: stack amount = the power's amount); the boss-seen mark is profile.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let n = if g.ascension_level >= 19 { 3 } else { 2 };
        let p = artifact_power::new(me, n);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:103-128). BEAM: the "ATTACK" state, a Wait, twice `damage.get(0)`, two
    /// Dazed in the discard pile, then `isAttacking` false. SQUARE_OF_PROTECTION: over the
    /// group's list (an enhanced-for whose body only queues) `GainBlockAction(m, this, 16)` and,
    /// from A19, `ApplyPowerAction(m, this, new PlatedArmorPower(m, 3), 3)` for every monster,
    /// dead or not, then `isAttacking` true. Then the RollMoveAction.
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
                let tmpl = abstract_card::make_copy(CardId::Dazed, &mut g.ids);
                let c = g.cards.push(tmpl);
                add_to_bottom(
                    g,
                    Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, 2)),
                );
                Self::f_mut(g, m).is_attacking = false;
            }
            SQUARE_OF_PROTECTION => {
                let mut mi = 0;
                while let Some(o) = g.mons.ref_at(mi) {
                    let cme_len = g.mons.list.len();
                    mi += 1;
                    let other = Creature::Monster(o);
                    let a = GainBlockAction::new(Some(other), Some(me), 16);
                    add_to_bottom(g, Action::GainBlock(a));
                    if g.ascension_level >= 19 {
                        let p = plated_armor_power::new(other, 3);
                        let a = ApplyPowerAction::new(g, Some(other), Some(me), p, 3);
                        add_to_bottom(g, Action::ApplyPower(a));
                    }
                    crate::cme_guard!(cme_len, g.mons.list.len(), mi);
                }
                Self::f_mut(g, m).is_attacking = true;
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:131-139): Beam (`ATTACK_DEBUFF`, `damage.get(0).base`, 2, true) while
    /// `isAttacking`, else the square (`DEFEND_BUFF` from A19, `DEFEND` below).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).is_attacking {
            cov_leaf!(g, ID, LEAF_BEAM);
            let dmg = g.mons.get(m).damage[0].base;
            abstract_monster::set_move(g, m, BEAM, Intent::AttackDebuff, dmg, 2, true);
        } else {
            cov_leaf!(g, ID, LEAF_SQUARE);
            let intent = if g.ascension_level >= 19 {
                Intent::DefendBuff
            } else {
                Intent::Defend
            };
            abstract_monster::set_move_named(g, m, SQUARE_OF_PROTECTION, intent);
        }
    }

    /// `die()` (:142-152): `super.die()`, then once the group is basically dead the shake and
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
mod tests {
    use super::*;
    use crate::generated::ids::PowerId;
    use crate::monsters::beyond::donu::tests::donu_and_deca;

    /// Java-cited (J:monsters/beyond/Deca.java:44-100): BOSS, the A4/A9/A19 values, Artifact
    /// after the pre-battle action, the first move is Beam (`ATTACK_DEBUFF`).
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, hp, beam, artifact) in [
            (0, 250, 10, 2),
            (4, 250, 12, 2),
            (9, 265, 12, 2),
            (19, 265, 12, 3),
        ] {
            let (g, deca, _donu) = donu_and_deca(asc);
            let mo = g.mons.get(deca);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp),
                (ID, EnemyType::Boss, hp),
                "A{asc}"
            );
            assert_eq!(mo.damage[0].base, beam);
            let mv = mo.move_.unwrap();
            assert_eq!(
                (mv.next_move, mv.intent, mv.base_damage, mv.multiplier),
                (BEAM, Intent::AttackDebuff, beam, 2)
            );
            let f = Deca::f(&g, deca);
            assert_eq!((f.beam_dmg, f.is_attacking), (beam, true));
            let me = Creature::Monster(deca);
            let p = g.core(me).powers[0];
            assert_eq!(
                (g.powers[p].id, g.powers[p].amount),
                (PowerId::Artifact, artifact)
            );
        }
    }

    /// :103-139: Beam hits twice and makes two Dazed, then flips to the square (DEFEND at A0,
    /// DEFEND_BUFF at A19), which blocks every listed monster (and Plated Armor from A19).
    #[test]
    fn beam_then_square() {
        for asc in [0, 19] {
            let (mut g, deca, _donu) = donu_and_deca(asc);
            g.mons.get_mut(deca).next_move = BEAM;
            let n = g.am.actions.len();
            Deca::take_turn(&mut g, deca);
            let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
            assert_eq!(
                classes,
                [
                    "actions.common.ChangeStateAction",
                    "actions.utility.WaitAction",
                    "actions.common.DamageAction",
                    "actions.common.DamageAction",
                    "actions.common.MakeTempCardInDiscardAction",
                    "actions.common.RollMoveAction",
                ]
            );
            assert!(!Deca::f(&g, deca).is_attacking);
            Deca::get_move(&mut g, deca, 50);
            let mv = g.mons.get(deca).move_.unwrap();
            let intent = if asc >= 19 {
                Intent::DefendBuff
            } else {
                Intent::Defend
            };
            assert_eq!((mv.next_move, mv.intent), (SQUARE_OF_PROTECTION, intent));
            g.mons.get_mut(deca).next_move = SQUARE_OF_PROTECTION;
            let n = g.am.actions.len();
            Deca::take_turn(&mut g, deca);
            let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
            let per_monster: Vec<&str> = if asc >= 19 {
                vec![
                    "actions.common.GainBlockAction",
                    "actions.common.ApplyPowerAction",
                ]
            } else {
                vec!["actions.common.GainBlockAction"]
            };
            let mut want = Vec::new();
            for _ in 0..2 {
                want.extend(per_monster.iter().copied());
            }
            want.push("actions.common.RollMoveAction");
            assert_eq!(classes, want, "A{asc}");
            assert!(Deca::f(&g, deca).is_attacking);
        }
    }
}
