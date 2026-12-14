//! Java: com/megacrit/cardcrawl/monsters/beyond/Nemesis.java (M5, track MBE).
//!
//! The A3 fire damage, the A8 HP and the A18 Burn count are ported literally; A0 and A20 are
//! verified by lockstep (the spec's `ascension`). Intangible is reapplied at the end of every
//! turn it is missing (so it holds every other turn), and its own `damage` override caps a hit
//! at 1 while it holds (`AbstractMonster.damage` caps for `IntangiblePlayer` only).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::intangible_power;
use crate::{rng, site};

/// `Nemesis`.
pub struct Nemesis;

/// The generated id the class registers under (`MonsterId::Nemesis`).
pub const ID: MonsterId = MonsterId::Nemesis;

crate::java_fields! {
    /// J:monsters/beyond/Nemesis.java:41-51
    pub struct Fields {
        fire_dmg: i32 = "fireDmg",
        scythe_cooldown: i32 = "scytheCooldown",
        first_move: bool = "firstMove",
    }
}

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   fireTimer: float
//   eye1: Bone
//   eye2: Bone
//   eye3: Bone

/// `TRI_ATTACK` (:43).
pub const TRI_ATTACK: i8 = 2;
/// `SCYTHE` (:44).
pub const SCYTHE: i8 = 3;
/// `TRI_BURN` (:45).
pub const TRI_BURN: i8 = 4;

const LEAF_FIRST_LT50_TRI_ATTACK: usize = 0;
const LEAF_FIRST_GE50_TRI_BURN: usize = 1;
const LEAF_LT30_SCYTHE: usize = 2;
const LEAF_LT30_BOOL_TRI_ATTACK: usize = 3;
const LEAF_LT30_BOOL_TRI_BURN_AFTER_TRI_ATTACKS: usize = 4;
const LEAF_LT30_TRI_BURN: usize = 5;
const LEAF_LT30_TRI_ATTACK_AFTER_TRI_BURN: usize = 6;
const LEAF_LT65_TRI_ATTACK: usize = 7;
const LEAF_LT65_BOOL_TRI_BURN_ON_COOLDOWN: usize = 8;
const LEAF_LT65_BOOL_SCYTHE: usize = 9;
const LEAF_LT65_TRI_BURN: usize = 10;
const LEAF_GE65_TRI_BURN: usize = 11;
const LEAF_GE65_SCYTHE: usize = 12;
const LEAF_GE65_TRI_ATTACK: usize = 13;

/// `new Nemesis()` (:53-78); the monster joins the current group. `super(…, 185, …, offsetX
/// 0.0F, offsetY 0.0F)`, then one `monsterHpRng` draw (`setHp(200)` from A8, else `setHp(185)`:
/// `setHp(hp, hp)`, a draw either way), `fireDmg` 7 from A3 (else 6), and the DamageInfos 45
/// and `fireDmg`.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:42, :46, :51) run after `super(...)`, before the body:
    // `scytheCooldown = 0`, `firstMove = true`.
    let ai = MonsterAi::Nemesis(Fields {
        fire_dmg: 0,
        scythe_cooldown: 0,
        first_move: true,
    });
    g.mons.push_new(r, ID, 185, 0.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // loadAnimation, the idle track's MathUtils.random() time, the mix, the eye bones: cosmetic
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 200, 200);
    } else {
        abstract_monster::set_hp(g, r, 185, 185);
    }
    let fire_dmg = if g.ascension_level >= 3 { 7 } else { 6 };
    Nemesis::f_mut(g, r).fire_dmg = fire_dmg;
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), 45));
    mo.damage.push(DamageInfo::normal(Some(me), fire_dmg));
    r
}

/// `playSfx()` (:190-197): `MathUtils.random(1)` (unseeded) picks the sound key only; one
/// SFXAction at the bottom either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

// `playDeathSfx()` (:199-206): an unseeded `MathUtils.random(1)` and a sound: nothing queued.

/// `setMove(2, ATTACK, fireDmg, 3, true)`.
fn set_tri_attack(g: &mut Game, m: MonRef) {
    let dmg = Nemesis::f(g, m).fire_dmg;
    abstract_monster::set_move(g, m, TRI_ATTACK, Intent::Attack, dmg, 3, true);
}

/// `setMove(3, ATTACK, 45)` and `scytheCooldown = 2` (always set together).
fn set_scythe(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_dmg(g, m, SCYTHE, Intent::Attack, 45);
    Nemesis::f_mut(g, m).scythe_cooldown = 2;
}

/// `setMove(4, DEBUFF)`.
fn set_tri_burn(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, TRI_BURN, Intent::Debuff);
}

impl MonsterClass for Nemesis {
    /// Everything the class creates (IntangiblePower, Burn through MakeTempCardInDiscardAction,
    /// ApplyPowerAction, ChangeStateAction, DamageAction, RollMoveAction, SFXAction and the
    /// Wait and VFX placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("TRI_ATTACK", TRI_ATTACK),
        ("SCYTHE", SCYTHE),
        ("TRI_BURN", TRI_BURN),
    ];

    /// The A0 `getMove` leaves, in source order (:141-188): the first move (Tri-Attack below
    /// 50, else Tri-Burn); then by the roll's band (below 30, below 65, 65 and up), each with
    /// its `aiRng.randomBoolean()` fork (`bool` in the name) and its last-move rules. Three
    /// leaves are unreachable in a game (a unit test pins why): `scytheCooldown` is set to 2 by
    /// a Scythe and falls by one at every roll, so it is positive only at the roll right after
    /// a Scythe, when the last move is the Scythe; `lt30_bool_tri_burn_after_tri_attacks` and
    /// `lt65_bool_tri_burn_on_cooldown` need the cooldown positive with two Tri-Attacks last,
    /// and `lt30_tri_attack_after_tri_burn` needs it positive with a Tri-Burn last (the Scythe
    /// branch above them takes every other case). A must-hit miss on them is expected (R6).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_lt50_tri_attack",
        "first_ge50_tri_burn",
        "lt30_scythe",
        "lt30_bool_tri_attack",
        "lt30_bool_tri_burn_after_tri_attacks",
        "lt30_tri_burn",
        "lt30_tri_attack_after_tri_burn",
        "lt65_tri_attack",
        "lt65_bool_tri_burn_on_cooldown",
        "lt65_bool_scythe",
        "lt65_tri_burn",
        "ge65_tri_burn",
        "ge65_scythe",
        "ge65_tri_attack",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (inner `randomBoolean()` draws, `lastMove`/`lastTwoMoves`); it writes by path
    /// (`scytheCooldown` falls by one at every roll and SCYTHE sets it to 2; the first roll
    /// clears `firstMove`): every path to one move leaves the same fields, and nothing else
    /// writes them, so `move_dist::as_if` may put back an outcome's fields as the roll left
    /// them. `takeTurn` changes no field the script reads and always queues the roll: the
    /// default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:81-113). TRI_ATTACK: three DamageActions with `damage.get(1)`. SCYTHE:
    /// the "ATTACK" state, the sound, a Wait and `damage.get(0)`. TRI_BURN: the sound, the
    /// shock wave (VFX) and 3 Burns (5 from A18) in the discard pile. Then, unless Intangible
    /// is already held, `ApplyPowerAction(this, this, new IntangiblePower(this, 1))` (the
    /// three-argument form: stack amount = the power's amount, 1), and the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            TRI_ATTACK => {
                for _ in 0..3 {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            SCYTHE => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                play_sfx(g);
                // WaitAction(0.4F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            TRI_BURN => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                // VFXAction(this, new ShockWaveEffect(...), 1.5F)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let n = if g.ascension_level >= 18 { 5 } else { 3 };
                let tmpl = abstract_card::make_copy(CardId::Burn, &mut g.ids);
                let c = g.cards.push(tmpl);
                add_to_bottom(
                    g,
                    Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, n)),
                );
            }
            _ => {}
        }
        if !has_power(g, me, PowerId::Intangible) {
            let p = intangible_power::new(me, 1);
            let stack = p.amount;
            let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
            add_to_bottom(g, Action::ApplyPower(a));
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `damage(info)` (:116-128): a positive hit while Intangible is held becomes 1; the "Hit"
    /// animation is cosmetic; then `super.damage(info)`.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        if info.output > 0 && has_power(g, Creature::Monster(m), PowerId::Intangible) {
            info.output = 1;
        }
        abstract_monster::damage(g, m, info);
    }

    /// `changeState(key)` (:131-138): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:141-188). The cooldown falls by one at every roll; Scythe sets it to 2.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        Self::f_mut(g, m).scythe_cooldown -= 1;
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            if num < 50 {
                cov_leaf!(g, ID, LEAF_FIRST_LT50_TRI_ATTACK);
                set_tri_attack(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_GE50_TRI_BURN);
                set_tri_burn(g, m);
            }
        } else if num < 30 {
            if !abstract_monster::last_move(g, m, SCYTHE) && Self::f(g, m).scythe_cooldown <= 0 {
                cov_leaf!(g, ID, LEAF_LT30_SCYTHE);
                set_scythe(g, m);
            } else if rng!(g, AiRng.random_boolean(), site!("Nemesis#getMove")) {
                if !abstract_monster::last_two_moves(g, m, TRI_ATTACK) {
                    cov_leaf!(g, ID, LEAF_LT30_BOOL_TRI_ATTACK);
                    set_tri_attack(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_LT30_BOOL_TRI_BURN_AFTER_TRI_ATTACKS);
                    set_tri_burn(g, m);
                }
            } else if !abstract_monster::last_move(g, m, TRI_BURN) {
                cov_leaf!(g, ID, LEAF_LT30_TRI_BURN);
                set_tri_burn(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT30_TRI_ATTACK_AFTER_TRI_BURN);
                set_tri_attack(g, m);
            }
        } else if num < 65 {
            if !abstract_monster::last_two_moves(g, m, TRI_ATTACK) {
                cov_leaf!(g, ID, LEAF_LT65_TRI_ATTACK);
                set_tri_attack(g, m);
            } else if rng!(g, AiRng.random_boolean(), site!("Nemesis#getMove")) {
                if Self::f(g, m).scythe_cooldown > 0 {
                    cov_leaf!(g, ID, LEAF_LT65_BOOL_TRI_BURN_ON_COOLDOWN);
                    set_tri_burn(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_LT65_BOOL_SCYTHE);
                    set_scythe(g, m);
                }
            } else {
                cov_leaf!(g, ID, LEAF_LT65_TRI_BURN);
                set_tri_burn(g, m);
            }
        } else if !abstract_monster::last_move(g, m, TRI_BURN) {
            cov_leaf!(g, ID, LEAF_GE65_TRI_BURN);
            set_tri_burn(g, m);
        } else if rng!(g, AiRng.random_boolean(), site!("Nemesis#getMove"))
            && Self::f(g, m).scythe_cooldown <= 0
        {
            cov_leaf!(g, ID, LEAF_GE65_SCYTHE);
            set_scythe(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE65_TRI_ATTACK);
            set_tri_attack(g, m);
        }
    }

    /// `die()` (:209-212): the death sound (unseeded, display), then `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

// `update()` (:215-226): `super.update()`, then while not dying `fireTimer` paces three
// NemesisFireParticles at the eye bones (`Gdx.graphics.getDeltaTime()`): rendering only, no hook.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Nemesis combat at its first decision.
    fn nemesis(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::Nemesis);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/beyond/Nemesis.java:53-78): ELITE, the A3/A8 values, the two
    /// DamageInfos, the cooldown after the first roll (-1) and `firstMove` cleared by it.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, fire) in [(0, 185, 6), (3, 185, 7), (8, 200, 7), (20, 200, 7)] {
            let (g, r) = nemesis(asc);
            let mo = g.mons.get(r);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp),
                (ID, EnemyType::Elite, hp),
                "A{asc}"
            );
            assert_eq!((mo.damage[0].base, mo.damage[1].base), (45, fire));
            let f = Nemesis::f(&g, r);
            assert_eq!(
                (f.fire_dmg, f.scythe_cooldown, f.first_move),
                (fire, -1, false)
            );
        }
    }

    /// :141-188: the first move by the roll; then Scythe below 30 off cooldown (which it sets to
    /// 2, so the next two rolls cannot pick it on that branch), Tri-Attack below 65 unless the
    /// last two were Tri-Attacks, Tri-Burn at 65 and up unless the last was a Tri-Burn.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = nemesis(0);
        g.mons.get_mut(m).move_history.clear();
        let f = Nemesis::f_mut(&mut g, m);
        f.first_move = true;
        f.scythe_cooldown = 0;
        Nemesis::get_move(&mut g, m, 10);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.multiplier, mv.is_multi_damage),
            (TRI_ATTACK, 3, true)
        );
        assert_eq!(mv.base_damage, 6);
        Nemesis::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SCYTHE);
        assert_eq!(Nemesis::f(&g, m).scythe_cooldown, 2);
        Nemesis::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TRI_ATTACK);
        Nemesis::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TRI_ATTACK);
        assert_eq!(Nemesis::f(&g, m).scythe_cooldown, 0);
        Nemesis::get_move(&mut g, m, 90);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TRI_BURN);
        // 65 and up after a Tri-Burn draws `randomBoolean()` once.
        let counter = g.rng.ai.counter;
        Nemesis::get_move(&mut g, m, 90);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == SCYTHE || mv == TRI_ATTACK, "{mv}");
    }

    /// :141-188, the leaves a game cannot reach (the AI_LEAVES comment): after a Scythe the
    /// cooldown is 1 at the next roll (the Scythe is the last move) and 0 at the one after, so
    /// with two Tri-Attacks or a Tri-Burn as the latest moves the cooldown is never positive:
    /// below 30 the Scythe branch takes the roll, and 30 to 64 after two Tri-Attacks the
    /// `randomBoolean()` fork can only pick the Scythe.
    #[test]
    fn scythe_cooldown_expires_with_the_move_lockouts() {
        let (mut g, m) = nemesis(0);
        g.mons.get_mut(m).move_history.clear();
        Nemesis::f_mut(&mut g, m).first_move = false;
        Nemesis::f_mut(&mut g, m).scythe_cooldown = 0;
        Nemesis::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SCYTHE);
        assert_eq!(Nemesis::f(&g, m).scythe_cooldown, 2);
        // The roll after the Scythe: cooldown 1, Tri-Attack (below 65, no two Tri-Attacks yet).
        Nemesis::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TRI_ATTACK);
        assert_eq!(Nemesis::f(&g, m).scythe_cooldown, 1);
        // The next: cooldown 0, a second Tri-Attack.
        Nemesis::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TRI_ATTACK);
        assert_eq!(Nemesis::f(&g, m).scythe_cooldown, 0);
        // Two Tri-Attacks last and the cooldown gone: below 30 is the Scythe, no fork drawn;
        // 30 to 64 forks, and the fork's cooldown branch picks the Scythe.
        let counter = g.rng.ai.counter;
        Nemesis::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SCYTHE);
        assert_eq!(g.rng.ai.counter, counter);
        g.mons.get_mut(m).move_history.clear();
        g.mons
            .get_mut(m)
            .move_history
            .extend([TRI_ATTACK, TRI_ATTACK]);
        Nemesis::f_mut(&mut g, m).scythe_cooldown = 1;
        let counter = g.rng.ai.counter;
        Nemesis::get_move(&mut g, m, 40);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == SCYTHE || mv == TRI_BURN, "{mv}");
        assert!(Nemesis::f(&g, m).scythe_cooldown <= 0 || mv == SCYTHE);
    }

    /// :116-128: a hit while Intangible is held does 1 (the monsters' Intangible, which the base
    /// `damage` does not cap); `super.damage` then applies it.
    #[test]
    fn damage_caps_at_one_under_intangible() {
        let (mut g, m) = nemesis(0);
        let me = Creature::Monster(m);
        let p = g.powers.alloc(intangible_power::new(me, 1));
        g.core_mut(me).powers.push(p);
        let hp = g.mons.get(m).c.hp;
        let mut info = DamageInfo::normal(Some(Creature::Player), 20);
        info.output = 20;
        Nemesis::damage(&mut g, m, &mut info);
        assert_eq!(info.output, 1);
        assert_eq!(g.mons.get(m).c.hp, hp - 1);
    }
}
