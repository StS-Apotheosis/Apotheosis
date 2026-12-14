//! Java: com/megacrit/cardcrawl/monsters/city/BanditBear.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 Dexterity loss are ported literally and verified by lockstep at A0
//! and A20 (the spec's `ascension`). Its moves after the first are set by SetMoveActions (no
//! RollMoveAction); its death makes every other monster not dead or dying `deathReact()`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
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
use crate::powers::dexterity_power;

/// `BanditBear`.
pub struct BanditBear;

/// The generated id the class registers under (`MonsterId::BanditBear`).
pub const ID: MonsterId = MonsterId::BanditBear;

crate::java_fields! {
    /// J:monsters/city/BanditBear.java:37-39
    pub struct Fields {
        maul_dmg: i32 = "maulDmg",
        lunge_dmg: i32 = "lungeDmg",
        con_reduction: i32 = "con_reduction",
    }
}

/// `MAUL` (:40).
pub const MAUL: i8 = 1;
/// `BEAR_HUG` (:41).
pub const BEAR_HUG: i8 = 2;
/// `LUNGE` (:42).
pub const LUNGE: i8 = 3;

/// `LUNGE_DEFENSE` (:34): Lunge's Block.
const LUNGE_DEFENSE: i32 = 9;

/// `new BanditBear(x, y)` (:44-73); the monster joins the current group. `super(…, 42, …)`; one
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::BanditBear(Fields {
        maul_dmg: 0,
        lunge_dmg: 0,
        con_reduction: 0,
    });
    g.mons.push_new(r, ID, 42, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 40, 44);
    } else {
        abstract_monster::set_hp(g, r, 38, 42);
    }
    let (maul_dmg, lunge_dmg) = if g.ascension_level >= 2 {
        (20, 10)
    } else {
        (18, 9)
    };
    let con_reduction = if g.ascension_level >= 17 { -4 } else { -2 };
    let f = BanditBear::f_mut(g, r);
    f.maul_dmg = maul_dmg;
    f.lunge_dmg = lunge_dmg;
    f.con_reduction = con_reduction;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), maul_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), lunge_dmg));
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    r
}

/// `SetMoveAction(this, 3, ATTACK_DEFEND, damage.get(1).base)`.
fn set_move_lunge(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    let a = SetMoveAction::new_dmg(m, LUNGE, Intent::AttackDefend, base);
    add_to_bottom(g, Action::SetMove(a));
}

impl MonsterClass for BanditBear {
    /// Everything the class creates (DexterityPower, ApplyPowerAction, DamageAction,
    /// GainBlockAction, SetMoveAction, ChangeStateAction, the Wait and slow-attack
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("MAUL", MAUL), ("BEAR_HUG", BEAR_HUG), ("LUNGE", LUNGE)];

    /// The A0 `getMove` leaves (:133-135): always BEAR_HUG; `takeTurn` sets the rest.
    const AI_LEAVES: &'static [&'static str] = &["BEAR_HUG"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// BEAR_HUG, no draw); every later move is `takeTurn`'s own, by a `SetMoveAction` and
    /// without a draw: [`BanditBear::script_after`]. No trigger sets a move (`changeState` and
    /// `damage` are animations; `die` only makes the others react).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:76-100), with their arguments:
    /// BEAR_HUG and MAUL are followed by LUNGE, LUNGE by MAUL.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            MAUL | BEAR_HUG => {
                let base = g.mons.get(m).damage[1].base;
                abstract_monster::set_move_dmg(g, m, LUNGE, Intent::AttackDefend, base);
            }
            LUNGE => {
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, MAUL, Intent::Attack, base);
            }
            _ => {}
        }
    }

    /// `takeTurn()` (:76-100). MAUL: the "MAUL" state, a Wait, a DamageAction with
    /// `damage.get(0)`, then LUNGE (a SetMoveAction). BEAR_HUG: the slow attack, Dexterity
    /// `con_reduction` on the player, then LUNGE. LUNGE: the slow attack, a DamageAction with
    /// `damage.get(1)`, 9 Block, then MAUL (a SetMoveAction). No RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            MAUL => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "MAUL")));
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                set_move_lunge(g, m);
            }
            BEAR_HUG => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let amt = Self::f(g, m).con_reduction;
                let p = dexterity_power::new(Creature::Player, amt);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                set_move_lunge(g, m);
            }
            LUNGE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), LUNGE_DEFENSE)),
                );
                let base = g.mons.get(m).damage[0].base;
                let a = SetMoveAction::new_dmg(m, MAUL, Intent::Attack, base);
                add_to_bottom(g, Action::SetMove(a));
            }
            _ => {}
        }
    }

    /// `changeState(key)` (:103-109): "MAUL" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:112-119): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:122-130): `super.die()`, then over the room's list (an enhanced-for whose body
    /// only calls the hook, which only queues) `deathReact()` on every monster neither dead nor
    /// dying (the Bear itself is dying by then).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let c = &g.mons.get(o).c;
            if !c.is_dead && !c.is_dying {
                crate::monsters::death_react(g, o);
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// `getMove(num)` (:133-135): `setMove(2, STRONG_DEBUFF)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        abstract_monster::set_move_named(g, m, BEAR_HUG, Intent::StrongDebuff);
    }
}
