//! Java: com/megacrit/cardcrawl/monsters/city/Healer.java (M5 track MC).
//!
//! The A2 damage and Strength, A7 HP and A17 values and move rule are ported literally and
//! verified by lockstep at A0 and A20 (the spec's `ascension`). Its Heal and Buff go to every
//! monster of the room that is neither dying nor escaping, itself included.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::heal_action::HealAction;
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
use crate::powers::{frail_power, strength_power};

/// `Healer`.
pub struct Healer;

/// The generated id the class registers under (`MonsterId::Healer`).
pub const ID: MonsterId = MonsterId::Healer;

crate::java_fields! {
    /// J:monsters/city/Healer.java:39-41
    pub struct Fields {
        magic_dmg: i32 = "magicDmg",
        str_amt: i32 = "strAmt",
        heal_amt: i32 = "healAmt",
    }
}

/// `ATTACK` (:42).
pub const ATTACK: i8 = 1;
/// `HEAL` (:43).
pub const HEAL: i8 = 2;
/// `BUFF` (:44).
pub const BUFF: i8 = 3;

const LEAF_HEAL: usize = 0;
const LEAF_GE40_ATTACK: usize = 1;
const LEAF_BUFF: usize = 2;
const LEAF_ATTACK_AFTER_TWO_BUFFS: usize = 3;

/// `new Healer(x, y)` (:46-74); the monster joins the current group. `super(…, 56, …)`; one
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Healer(Fields {
        magic_dmg: 0,
        str_amt: 0,
        heal_amt: 0,
    });
    g.mons.push_new(r, ID, 56, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 50, 58);
    } else {
        abstract_monster::set_hp(g, r, 48, 56);
    }
    let (magic_dmg, str_amt, heal_amt) = if g.ascension_level >= 17 {
        (9, 4, 20)
    } else if g.ascension_level >= 2 {
        (9, 3, 16)
    } else {
        (8, 2, 16)
    };
    let f = Healer::f_mut(g, r);
    f.magic_dmg = magic_dmg;
    f.str_amt = str_amt;
    f.heal_amt = heal_amt;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), magic_dmg));
    // loadAnimation, the mix, the Idle track's MathUtils.random() time, the time scale: cosmetic
    r
}

/// `playSfx()` (:112-118): one SFXAction (its key from the unseeded `MathUtils.randomBoolean()`).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

/// `setMove(1, ATTACK_DEBUFF, damage.get(0).base)`.
fn set_attack(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, ATTACK, Intent::AttackDebuff, base);
}

impl MonsterClass for Healer {
    /// Everything the class creates (FrailPower, StrengthPower, HealAction, ApplyPowerAction,
    /// DamageAction, ChangeStateAction, SFXAction, RollMoveAction, the Wait and slow-attack
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("ATTACK", ATTACK), ("HEAL", HEAL), ("BUFF", BUFF)];

    /// The A0 `getMove` leaves, in source order (:142-176; the A17 conditions at :151-155 and
    /// :161-165 are not A0 leaves).
    const AI_LEAVES: &'static [&'static str] =
        &["heal", "ge40_attack", "buff", "attack_after_two_buffs"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside, writes no field and reads the history and the room's
    /// monsters (`needToHeal`: the HP missing over those neither dying nor escaping).
    /// `takeTurn` always queues the roll, and its HEAL heals those monsters before it:
    /// [`Healer::script_after`]. The move after the current one is a forecast in one respect:
    /// the missing HP is read as it stands (less the Heal's own), and the player's hits before
    /// the roll add to it.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): HEAL's `HealAction`s (:91-95: `healAmt` for every monster
    /// neither dying nor escaping, capped at its maximum, J:monsters/AbstractMonster.java:384-401;
    /// no power changes a heal) run before the turn's `RollMoveAction`, so `getMove` reads what
    /// is still missing after them: the difference goes through the probe's hint. Every move is
    /// followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == HEAL {
            let heal_amt = Self::f(g, m).heal_amt;
            let mut healed = 0i32;
            for mo in &g.mons.list {
                if !mo.c.is_dying && !mo.c.is_escaping {
                    let missing = mo.c.max_hp.wrapping_sub(mo.c.hp);
                    healed = healed.wrapping_add(missing.min(heal_amt).max(0));
                }
            }
            crate::move_dist::set_hint(g, healed.wrapping_neg());
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `takeTurn()` (:77-110). ATTACK: `playSfx`, the slow attack, a DamageAction with
    /// `damage.get(0)` and Frail 2. HEAL: `playSfx`, the "STAFF_RAISE" state, a Wait, then
    /// `HealAction(m, this, healAmt)` for every monster of the room neither dying nor escaping.
    /// BUFF: the same with Strength `strAmt`. Then the RollMoveAction. The loops are
    /// enhanced-fors whose bodies only queue.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            ATTACK => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                let p = frail_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            HEAL | BUFF => {
                let heal = g.mons.get(m).next_move == HEAL;
                play_sfx(g);
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "STAFF_RAISE")),
                );
                // WaitAction(0.25F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let (heal_amt, str_amt) = {
                    let f = Self::f(g, m);
                    (f.heal_amt, f.str_amt)
                };
                let mut mi = 0;
                while let Some(o) = g.mons.ref_at(mi) {
                    let cme_len = g.mons.list.len();
                    mi += 1;
                    let mo = g.mons.get(o);
                    if !mo.c.is_dying && !mo.c.is_escaping {
                        let other = Creature::Monster(o);
                        if heal {
                            let a = HealAction::new(Some(other), Some(me), heal_amt);
                            add_to_bottom(g, Action::Heal(a));
                        } else {
                            let p = strength_power::new(other, str_amt);
                            let a = ApplyPowerAction::new(g, Some(other), Some(me), p, str_amt);
                            add_to_bottom(g, Action::ApplyPower(a));
                        }
                    }
                    crate::cme_guard!(cme_len, g.mons.list.len(), mi);
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:132-139): "STAFF_RAISE" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:142-176). `needToHeal` sums `maxHealth - currentHealth` over the room's
    /// monsters neither dying nor escaping. Heal when it is over 15 (20 at A17) unless the last
    /// two moves were Heal; else Attack from 40 unless the last two (A17: the last) were Attack;
    /// else Buff, but not three in a row (then Attack).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let mut need_to_heal = 0i32;
        for mo in &g.mons.list {
            if !mo.c.is_dying && !mo.c.is_escaping {
                need_to_heal = need_to_heal.wrapping_add(mo.c.max_hp.wrapping_sub(mo.c.hp));
            }
        }
        // Not Java (`crate::move_dist`): a hypothetical run after a HEAL reads the HP its
        // HealActions leave missing ([`Healer::script_after`]); 0 in every real call.
        need_to_heal = need_to_heal.wrapping_add(crate::move_dist::hint(g));
        if g.ascension_level >= 17 {
            if need_to_heal > 20 && !abstract_monster::last_two_moves(g, m, HEAL) {
                abstract_monster::set_move_named(g, m, HEAL, Intent::Buff);
                return;
            }
        } else if need_to_heal > 15 && !abstract_monster::last_two_moves(g, m, HEAL) {
            cov_leaf!(g, ID, LEAF_HEAL);
            abstract_monster::set_move_named(g, m, HEAL, Intent::Buff);
            return;
        }
        if g.ascension_level >= 17 {
            if num >= 40 && !abstract_monster::last_move(g, m, ATTACK) {
                set_attack(g, m);
                return;
            }
        } else if num >= 40 && !abstract_monster::last_two_moves(g, m, ATTACK) {
            cov_leaf!(g, ID, LEAF_GE40_ATTACK);
            set_attack(g, m);
            return;
        }
        if !abstract_monster::last_two_moves(g, m, BUFF) {
            if g.ascension_level < 17 {
                cov_leaf!(g, ID, LEAF_BUFF);
            }
            abstract_monster::set_move_named(g, m, BUFF, Intent::Buff);
        } else {
            if g.ascension_level < 17 {
                cov_leaf!(g, ID, LEAF_ATTACK_AFTER_TWO_BUFFS);
            }
            set_attack(g, m);
        }
    }

    /// `damage(info)` (:179-186): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:189-194): `playDeathSfx()` (an unseeded `MathUtils.random(2)` picking a sound),
    /// the time scale and the shake animation (cosmetic), then `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Centurion and Healer combat at its first decision; the Healer is second.
    fn pair(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::CenturionAndHealer);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[1].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/Healer.java:46-74): the A0/A2/A7/A17 values.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, vals) in [
            (0, 48..=56, (8, 2, 16)),
            (2, 48..=56, (9, 3, 16)),
            (7, 50..=58, (9, 3, 16)),
            (17, 50..=58, (9, 4, 20)),
        ] {
            let (g, r) = pair(asc);
            let mo = g.mons.get(r);
            assert_eq!(mo.id, ID);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            let f = Healer::f(&g, r);
            assert_eq!((f.magic_dmg, f.str_amt, f.heal_amt), vals, "A{asc}");
            assert_eq!(mo.damage[0].base, vals.0);
        }
    }

    /// :142-176: Heal once the room misses more than 15 HP (not three times in a row), Attack from
    /// 40, else Buff (not three in a row).
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = pair(0);
        g.mons.get_mut(m).move_history.clear();
        Healer::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BUFF);
        Healer::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, ATTACK);
        let c = g.mons.list[0].r;
        g.mons.get_mut(c).c.hp -= 16;
        Healer::get_move(&mut g, m, 0);
        Healer::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HEAL);
        Healer::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BUFF);
        Healer::get_move(&mut g, m, 0);
        Healer::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HEAL);
    }

    /// :86-96: Heal queues one HealAction per monster neither dying nor escaping, itself too.
    #[test]
    fn heal_goes_to_every_living_monster() {
        let (mut g, m) = pair(0);
        g.mons.get_mut(m).next_move = HEAL;
        let before = g.am.actions.len();
        Healer::take_turn(&mut g, m);
        let heals = |g: &Game| {
            g.am.actions
                .iter()
                .skip(before)
                .filter(|a| matches!(a, Action::Heal(_)))
                .count()
        };
        assert_eq!(heals(&g), 2);
        let (mut g, m) = pair(0);
        g.mons.list[0].c.is_escaping = true;
        g.mons.get_mut(m).next_move = HEAL;
        let before = g.am.actions.len();
        Healer::take_turn(&mut g, m);
        assert_eq!(
            g.am.actions
                .iter()
                .skip(before)
                .filter(|a| matches!(a, Action::Heal(_)))
                .count(),
            1
        );
    }
}
