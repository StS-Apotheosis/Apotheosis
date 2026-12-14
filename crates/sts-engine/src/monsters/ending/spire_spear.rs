//! Java: com/megacrit/cardcrawl/monsters/ending/SpireSpear.java (A4-M).
//!
//! The right half of Act 4's elite, Shield and Spear. The A3 damage and Skewer count, the A8 HP
//! and the A18 Artifact and Burns (into the draw pile instead of the discard pile) are ported
//! literally; A0 and A20 are verified by lockstep (the spec's `ascension`). Its death turns a
//! Surrounded player to the survivor and ends the facing (as Spire Shield's).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{artifact_power, strength_power};
use crate::{rng, site};

/// `SpireSpear`.
pub struct SpireSpear;

/// The generated id the class registers under (`MonsterId::SpireSpear`).
pub const ID: MonsterId = MonsterId::SpireSpear;

crate::java_fields! {
    /// J:monsters/ending/SpireSpear.java:29-34
    pub struct Fields {
        move_count: i32 = "moveCount",
        skewer_count: i32 = "skewerCount",
    }
}

/// `BURN_STRIKE` (:30).
pub const BURN_STRIKE: i8 = 1;
/// `PIERCER` (:31).
pub const PIERCER: i8 = 2;
/// `SKEWER` (:32).
pub const SKEWER: i8 = 3;

/// `BURN_STRIKE_COUNT` (:33): Burn Strike's hits (its intent's multiplier).
const BURN_STRIKE_COUNT: i32 = 2;

const LEAF_C0_BURN_STRIKE: usize = 0;
const LEAF_C0_PIERCER_AFTER_BURN_STRIKE: usize = 1;
const LEAF_C1_SKEWER: usize = 2;
const LEAF_C2_BOOL_PIERCER: usize = 3;
const LEAF_C2_BURN_STRIKE: usize = 4;

/// `new SpireSpear()` (:36-59); the monster joins the current group. `super(…, 160, …, offsetX
/// 70.0F, offsetY 10.0F)`; ELITE; the idle track's `MathUtils.random()` time, the mix and the
/// time scale are cosmetic; one `monsterHpRng` draw (`setHp(180)` from A8, else `setHp(160)`:
/// `setHp(hp, hp)`, a draw either way); from A3 `skewerCount` 4 and the DamageInfos 6 and 10,
/// else 3, 5 and 10.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialiser (:29) runs after `super(...)`: `moveCount = 0`; `skewerCount` is set
    // below.
    let ai = MonsterAi::SpireSpear(Fields {
        move_count: 0,
        skewer_count: 0,
    });
    g.mons.push_new(r, ID, 160, 70.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // loadAnimation, setAnimation, e.setTime(e.getEndTime() * MathUtils.random()), setMix,
    // setTimeScale: cosmetic
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 180, 180);
    } else {
        abstract_monster::set_hp(g, r, 160, 160);
    }
    let (skewer_count, burn_strike, skewer) = if g.ascension_level >= 3 {
        (4, 6, 10)
    } else {
        (3, 5, 10)
    };
    SpireSpear::f_mut(g, r).skewer_count = skewer_count;
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::new(Some(me), burn_strike, DamageType::Normal));
    mo.damage
        .push(DamageInfo::new(Some(me), skewer, DamageType::Normal));
    r
}

/// `setMove(1, ATTACK_DEBUFF, damage.get(0).base, 2, true)`.
fn set_burn_strike(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[0].base;
    abstract_monster::set_move(
        g,
        m,
        BURN_STRIKE,
        Intent::AttackDebuff,
        dmg,
        BURN_STRIKE_COUNT,
        true,
    );
}

/// `setMove(2, BUFF)`.
fn set_piercer(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, PIERCER, Intent::Buff);
}

impl MonsterClass for SpireSpear {
    /// Everything the class creates (ArtifactPower, StrengthPower, Burn through
    /// MakeTempCardInDiscardAction and MakeTempCardInDrawPileAction, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, RemoveSpecificPowerAction, RollMoveAction and the Wait
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BURN_STRIKE", BURN_STRIKE),
        ("PIERCER", PIERCER),
        ("SKEWER", SKEWER),
    ];

    /// The A0 `getMove` leaves, in source order (:104-125), by `moveCount % 3`: 0 is Burn
    /// Strike unless it was the last move, then Piercer; 1 is Skewer; 2 is
    /// `aiRng.randomBoolean()`, Piercer or Burn Strike.
    const AI_LEAVES: &'static [&'static str] = &[
        "c0_burn_strike",
        "c0_piercer_after_burn_strike",
        "c1_skewer",
        "c2_bool_piercer",
        "c2_burn_strike",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (one `randomBoolean()` at `moveCount % 3 == 2`, `lastMove`); it raises `moveCount`
    /// on every path. `takeTurn` changes no field it reads and always queues the roll: the
    /// default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:62-68): `ApplyPowerAction(this, this, new ArtifactPower(this,
    /// n))` with n = 2 from A18, else 1 (the three-argument form: stack amount = the power's
    /// amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let n = if g.ascension_level >= 18 { 2 } else { 1 };
        let p = artifact_power::new(me, n);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:71-101). BURN_STRIKE: twice the "ATTACK" state, a Wait and
    /// `damage.get(0)`; then two Burns: from A18 `MakeTempCardInDrawPileAction(new Burn(), 2,
    /// false, true)` (no random spot, auto position), else `MakeTempCardInDiscardAction(new
    /// Burn(), 2)`. PIERCER: Strength 2 on every monster of the room (stack 2), in list order
    /// (dead ones too: the action skips them). SKEWER: `skewerCount` times the "ATTACK" state, a
    /// Wait and `damage.get(1)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BURN_STRIKE => {
                for _ in 0..2 {
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                    // WaitAction(0.15F): FAST_MODE clamps it
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
                let tmpl = abstract_card::make_copy(CardId::Burn, &mut g.ids);
                let c = g.cards.push(tmpl);
                if g.ascension_level >= 18 {
                    let a = MakeTempCardInDrawPileAction::new4(c, 2, false, true);
                    add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
                } else {
                    let a = MakeTempCardInDiscardAction::new(c, 2);
                    add_to_bottom(g, Action::MakeTempCardInDiscard(a));
                }
            }
            PIERCER => {
                let mut i = 0;
                while let Some(o) = g.mons.ref_at(i) {
                    let cme_len = g.mons.list.len();
                    i += 1;
                    let other = Creature::Monster(o);
                    let p = strength_power::new(other, 2);
                    let a = ApplyPowerAction::new(g, Some(other), Some(me), p, 2);
                    add_to_bottom(g, Action::ApplyPower(a));
                    crate::cme_guard!(cme_len, g.mons.list.len(), i);
                }
            }
            SKEWER => {
                for _ in 0..Self::f(g, m).skewer_count {
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                    // WaitAction(0.05F): FAST_MODE clamps it
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    // superFast (`skipWait`): read only under !FAST_MODE
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:104-125): by `moveCount % 3` (`AI_LEAVES`), then `moveCount++`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        match Self::f(g, m).move_count % 3 {
            0 => {
                if !abstract_monster::last_move(g, m, BURN_STRIKE) {
                    cov_leaf!(g, ID, LEAF_C0_BURN_STRIKE);
                    set_burn_strike(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C0_PIERCER_AFTER_BURN_STRIKE);
                    set_piercer(g, m);
                }
            }
            1 => {
                cov_leaf!(g, ID, LEAF_C1_SKEWER);
                let dmg = g.mons.get(m).damage[1].base;
                let n = Self::f(g, m).skewer_count;
                abstract_monster::set_move(g, m, SKEWER, Intent::Attack, dmg, n, true);
            }
            _ => {
                if rng!(g, AiRng.random_boolean(), site!("SpireSpear#getMove")) {
                    cov_leaf!(g, ID, LEAF_C2_BOOL_PIERCER);
                    set_piercer(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C2_BURN_STRIKE);
                    set_burn_strike(g, m);
                }
            }
        }
        Self::f_mut(g, m).move_count += 1;
    }

    /// `changeState(key)` (:128-141): "SLOW_ATTACK" and "ATTACK" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:144-151): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:154-169): `super.die()`, then for every monster of the room neither dead nor
    /// dying (the Shield), in list order: a Surrounded player turns to face it
    /// (`flipHorizontal = m.drawX < player.drawX`) and loses Surrounded
    /// (`RemoveSpecificPowerAction(player, player, "Surrounded")` at the bottom), and its Back
    /// Attack comes off (`RemoveSpecificPowerAction(m, m, "BackAttack")`).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        let mut i = 0;
        while let Some(o) = g.mons.ref_at(i) {
            let cme_len = g.mons.list.len();
            i += 1;
            let (dead, dying, draw_x) = {
                let c = &g.mons.get(o).c;
                (c.is_dead, c.is_dying, c.draw_x)
            };
            if !dead && !dying {
                if has_power(g, Creature::Player, PowerId::Surrounded) {
                    g.player.c.flip_horizontal = draw_x < g.player.c.draw_x;
                    let a = RemoveSpecificPowerAction::by_id(
                        Some(Creature::Player),
                        Some(Creature::Player),
                        PowerId::Surrounded,
                    );
                    add_to_bottom(g, Action::RemoveSpecificPower(a));
                }
                let mo = Creature::Monster(o);
                if has_power(g, mo, PowerId::BackAttack) {
                    let a =
                        RemoveSpecificPowerAction::by_id(Some(mo), Some(mo), PowerId::BackAttack);
                    add_to_bottom(g, Action::RemoveSpecificPower(a));
                }
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), i);
        }
    }
}
