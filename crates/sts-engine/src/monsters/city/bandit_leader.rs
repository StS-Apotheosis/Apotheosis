//! Java: com/megacrit/cardcrawl/monsters/city/BanditLeader.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 Weak and repeated Cross Slash are ported literally and verified
//! by lockstep at A0 and A20 (the spec's `ascension`). Its moves after the first are set by
//! SetMoveActions (no RollMoveAction).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::weak_power;

/// `BanditLeader`.
pub struct BanditLeader;

/// The generated id the class registers under (`MonsterId::BanditLeader`).
pub const ID: MonsterId = MonsterId::BanditLeader;

crate::java_fields! {
    /// J:monsters/city/BanditLeader.java:36-38
    pub struct Fields {
        slash_dmg: i32 = "slashDmg",
        agonize_dmg: i32 = "agonizeDmg",
        weak_amount: i32 = "weakAmount",
    }
}

/// `CROSS_SLASH` (:39).
pub const CROSS_SLASH: i8 = 1;
/// `MOCK` (:40).
pub const MOCK: i8 = 2;
/// `AGONIZING_SLASH` (:41).
pub const AGONIZING_SLASH: i8 = 3;

/// `new BanditLeader(x, y)` (:43-74); the monster joins the current group. `super(…, 39, …)`;
/// `weakAmount` is set before the one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::BanditLeader(Fields {
        slash_dmg: 0,
        agonize_dmg: 0,
        weak_amount: 0,
    });
    g.mons.push_new(r, ID, 39, x, ai);
    // dialogX/Y: text position
    let weak_amount = if g.ascension_level >= 17 { 3 } else { 2 };
    BanditLeader::f_mut(g, r).weak_amount = weak_amount;
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 37, 41);
    } else {
        abstract_monster::set_hp(g, r, 35, 39);
    }
    let (slash_dmg, agonize_dmg) = if g.ascension_level >= 2 {
        (17, 12)
    } else {
        (15, 10)
    };
    let f = BanditLeader::f_mut(g, r);
    f.slash_dmg = slash_dmg;
    f.agonize_dmg = agonize_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), slash_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), agonize_dmg));
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    r
}

/// `SetMoveAction(this, 3, ATTACK_DEBUFF, damage.get(1).base)`.
fn set_move_agonize(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    let a = SetMoveAction::new_dmg(m, AGONIZING_SLASH, Intent::AttackDebuff, base);
    add_to_bottom(g, Action::SetMove(a));
}

/// `SetMoveAction(this, 1, ATTACK, damage.get(0).base)`.
fn set_move_cross_slash(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    let a = SetMoveAction::new_dmg(m, CROSS_SLASH, Intent::Attack, base);
    add_to_bottom(g, Action::SetMove(a));
}

impl MonsterClass for BanditLeader {
    /// Everything the class creates (WeakPower, ApplyPowerAction, DamageAction, SetMoveAction,
    /// ChangeStateAction, the Talk and Wait placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("CROSS_SLASH", CROSS_SLASH),
        ("MOCK", MOCK),
        ("AGONIZING_SLASH", AGONIZING_SLASH),
    ];

    /// The A0 `getMove` leaves (:146-148): always MOCK; `takeTurn` sets the rest.
    const AI_LEAVES: &'static [&'static str] = &["MOCK"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// MOCK, no draw); every later move is `takeTurn`'s own, by a `SetMoveAction` and without a
    /// draw; at A17 its CROSS_SLASH reads `lastTwoMoves(CROSS_SLASH)` over a history whose last
    /// entry is the executing move: [`BanditLeader::script_after`]. No trigger sets a move
    /// (`changeState`, `damage` and `deathReact` are animations and talk).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:84-124), with their arguments.
    /// The hook runs as `takeTurn` does, with the executing move the history's last entry, so
    /// `lastTwoMoves(CROSS_SLASH)` reads the same two entries (:91: a second CROSS_SLASH running
    /// is followed by AGONIZING_SLASH; below A17 every CROSS_SLASH is).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        let (cross, agonize) = {
            let d = &g.mons.get(m).damage;
            (d[0].base, d[1].base)
        };
        match a.next_move {
            CROSS_SLASH => {
                if g.ascension_level >= 17 && !abstract_monster::last_two_moves(g, m, CROSS_SLASH) {
                    abstract_monster::set_move_dmg(g, m, CROSS_SLASH, Intent::Attack, cross);
                } else {
                    abstract_monster::set_move_dmg(
                        g,
                        m,
                        AGONIZING_SLASH,
                        Intent::AttackDebuff,
                        agonize,
                    );
                }
            }
            MOCK => {
                abstract_monster::set_move_dmg(
                    g,
                    m,
                    AGONIZING_SLASH,
                    Intent::AttackDebuff,
                    agonize,
                );
            }
            AGONIZING_SLASH => {
                abstract_monster::set_move_dmg(g, m, CROSS_SLASH, Intent::Attack, cross);
            }
            _ => {}
        }
    }

    /// `deathReact()` (:77-81): a TalkAction unless it is dead, dying, half-dead or escaping
    /// (`isDeadOrEscaped`).
    fn death_react(g: &mut Game, m: MonRef) {
        if !g.mons.get(m).is_dead_or_escaped() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
        }
    }

    /// `takeTurn()` (:84-124). CROSS_SLASH: the "STAB" state, a Wait, a DamageAction with
    /// `damage.get(0)`, then at A17 CROSS_SLASH again unless the last two moves were Cross Slash,
    /// else AGONIZING_SLASH (SetMoveActions). MOCK: a TalkAction (its line depends on whether a
    /// Bandit Bear is dying: display), then AGONIZING_SLASH. AGONIZING_SLASH: the "STAB" state,
    /// a Wait, a DamageAction with `damage.get(1)`, Weak `weakAmount`, then CROSS_SLASH. No
    /// RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            CROSS_SLASH => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "STAB")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                if g.ascension_level >= 17 && !abstract_monster::last_two_moves(g, m, CROSS_SLASH) {
                    set_move_cross_slash(g, m);
                } else {
                    set_move_agonize(g, m);
                }
            }
            MOCK => {
                // :79-86 the `bearLives` loop only picks the Talk's line.
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                set_move_agonize(g, m);
            }
            AGONIZING_SLASH => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "STAB")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let amt = Self::f(g, m).weak_amount;
                let p = weak_power::new(Creature::Player, amt, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                set_move_cross_slash(g, m);
            }
            _ => {}
        }
    }

    /// `changeState(key)` (:127-133): "STAB" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:136-143): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:146-148): `setMove(2, UNKNOWN)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        abstract_monster::set_move_named(g, m, MOCK, Intent::Unknown);
    }
}
