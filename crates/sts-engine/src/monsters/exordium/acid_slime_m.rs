//! Java: com/megacrit/cardcrawl/monsters/exordium/AcidSlime_M.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster, monster_group};
use crate::powers::weak_power;
use crate::rng;
use crate::rooms::RoomClass;
use crate::site;

/// `AcidSlimeM`.
pub struct AcidSlimeM;

/// The generated id the class registers under (`MonsterId::AcidSlimeM`).
pub const ID: MonsterId = MonsterId::AcidSlimeM;

/// `WOUND_TACKLE` (:41).
pub const WOUND_TACKLE: i8 = 1;
/// `NORMAL_TACKLE` (:42).
pub const NORMAL_TACKLE: i8 = 2;
/// `WEAK_LICK` (:43).
pub const WEAK_LICK: i8 = 4;

/// `new AcidSlime_M(x, y)` (:45-52): `this(x, y, 0, 32)`, then `setHp`. The monster joins the
/// current group.
pub fn new(g: &mut Game, x: f32, y: f32) -> MonRef {
    let r = new_with(g, x, y, 0, 32);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 29, 34);
    } else {
        abstract_monster::set_hp(g, r, 28, 32);
    }
    r
}

/// `new AcidSlime_M(x, y, poisonAmount, newHealth)` (:54-72), the form a Large slime's split
/// calls directly (with poison 0, the large slime's current HP); `new` calls it with `(0, 32)`.
pub fn new_with(g: &mut Game, x: f32, _y: f32, poison_amount: i32, new_health: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    // super(..., ignoreBlights = true): the Endless blight is out of scope either way.
    g.mons
        .push_new(r, ID, new_health, x, MonsterAi::AcidSlimeM(NoFields {}));
    let (wound, normal) = if g.ascension_level >= 2 {
        (8, 12)
    } else {
        (7, 10)
    };
    let owner = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(owner, wound));
    mo.damage.push(DamageInfo::normal(owner, normal));
    if poison_amount >= 1 {
        // `this.powers.add(new PoisonPower(this, this, poisonAmount))`: unreachable, every Java
        // caller passes 0 (PoisonPower's module docs), and PoisonPower is ported but not flipped.
        crate::content_missing(g, "AcidSlime_M with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time, SlimeAnimListener: cosmetic
    r
}

impl MonsterClass for AcidSlimeM {
    /// Everything it creates (WeakPower through
    /// ApplyPowerAction, Slimed through MakeTempCardInDiscardAction and its
    /// ShowCardAndAddToDiscardEffect, DamageAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("WOUND_TACKLE", WOUND_TACKLE),
        ("NORMAL_TACKLE", NORMAL_TACKLE),
        ("WEAK_LICK", WEAK_LICK),
    ];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), `getMove` :131-159: three
    /// `num` bands, each with one branch that draws (`randomBoolean()` at :133, `randomBoolean(0.4F)`
    /// at :143 and :152) and one that does not.
    const AI_LEAVES: &'static [&'static str] = &[
        "lt30_WOUND",
        "lt30_after2WOUND_bool_NORMAL",
        "lt30_after2WOUND_notbool_LICK",
        "lt70_NORMAL",
        "lt70_afterNORMAL_p40_WOUND",
        "lt70_afterNORMAL_notp40_LICK",
        "ge70_LICK",
        "ge70_after2LICK_p40_WOUND",
        "ge70_after2LICK_notp40_NORMAL",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (inner `randomBoolean` draws, `lastMove`/`lastTwoMoves`); the class has no field, and
    /// `takeTurn` queues the roll after each of its three moves: the default `script_after`. No
    /// trigger sets a move (a large slime's split child rolls at its spawn, like any spawn).
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:75-97). Case 2 falls through into `case 3: default: break`, adding nothing
    /// more; an unknown move queues nothing at all (no `RollMoveAction`).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            WOUND_TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                // new Slimed(): the template, held only by the action.
                let tmpl = abstract_card::make_copy(CardId::Slimed, &mut g.ids);
                let c = g.cards.push(tmpl);
                let a = MakeTempCardInDiscardAction::new(c, 1);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            NORMAL_TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
                // falls through to `case 3: default: break`
            }
            WEAK_LICK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            _ => {}
        }
    }

    /// `getMove(num)` (:100-160). The A17 branch (:101-130) is ported literally and verified
    /// by lockstep (the spec's `ascension`). The draws are `randomBoolean()` (:104, :133) and
    /// `randomBoolean(0.5F)`/`randomBoolean(0.4F)` (float literals, `ldc float`; checked with javap).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let wound = g.mons.get(m).damage[0].base;
        let normal = g.mons.get(m).damage[1].base;
        let set_wound = |g: &mut Game| {
            abstract_monster::set_move_dmg(g, m, WOUND_TACKLE, Intent::AttackDebuff, wound);
        };
        let set_normal = |g: &mut Game| {
            abstract_monster::set_move_dmg(g, m, NORMAL_TACKLE, Intent::Attack, normal);
        };
        let set_lick = |g: &mut Game| {
            abstract_monster::set_move_named(g, m, WEAK_LICK, Intent::Debuff);
        };
        if g.ascension_level >= 17 {
            if num < 40 {
                if abstract_monster::last_two_moves(g, m, WOUND_TACKLE) {
                    if rng!(g, AiRng.random_boolean(), site!("AcidSlime_M#getMove")) {
                        set_normal(g);
                    } else {
                        set_lick(g);
                    }
                } else {
                    set_wound(g);
                }
            } else if num < 80 {
                if abstract_monster::last_two_moves(g, m, NORMAL_TACKLE) {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.5),
                        site!("AcidSlime_M#getMove")
                    ) {
                        set_wound(g);
                    } else {
                        set_lick(g);
                    }
                } else {
                    set_normal(g);
                }
            } else if abstract_monster::last_move(g, m, WEAK_LICK) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.4),
                    site!("AcidSlime_M#getMove")
                ) {
                    set_wound(g);
                } else {
                    set_normal(g);
                }
            } else {
                set_lick(g);
            }
        } else if num < 30 {
            if abstract_monster::last_two_moves(g, m, WOUND_TACKLE) {
                if rng!(g, AiRng.random_boolean(), site!("AcidSlime_M#getMove")) {
                    cov_leaf!(g, ID, 1);
                    set_normal(g);
                } else {
                    cov_leaf!(g, ID, 2);
                    set_lick(g);
                }
            } else {
                cov_leaf!(g, ID, 0);
                set_wound(g);
            }
        } else if num < 70 {
            if abstract_monster::last_move(g, m, NORMAL_TACKLE) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.4),
                    site!("AcidSlime_M#getMove")
                ) {
                    cov_leaf!(g, ID, 4);
                    set_wound(g);
                } else {
                    cov_leaf!(g, ID, 5);
                    set_lick(g);
                }
            } else {
                cov_leaf!(g, ID, 3);
                set_normal(g);
            }
        } else if abstract_monster::last_two_moves(g, m, WEAK_LICK) {
            if rng!(
                g,
                AiRng.random_boolean_chance(0.4),
                site!("AcidSlime_M#getMove")
            ) {
                cov_leaf!(g, ID, 7);
                set_wound(g);
            } else {
                cov_leaf!(g, ID, 8);
                set_normal(g);
            }
        } else {
            cov_leaf!(g, ID, 6);
            set_lick(g);
        }
    }

    /// `die()` (:163-170): `super.die()`, then, once the group is basically dead in a
    /// `MonsterRoomBoss`, `onBossVictoryLogic()` and the SLIME unlock and achievement (profile).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        if monster_group::are_monsters_basically_dead(g)
            && g.room.class == RoomClass::MonsterRoomBoss
        {
            abstract_monster::on_boss_victory_logic(g, m);
            // UnlockTracker.hardUnlockOverride("SLIME"), unlockAchievement("SLIME_BOSS"): profile
        }
    }
}
