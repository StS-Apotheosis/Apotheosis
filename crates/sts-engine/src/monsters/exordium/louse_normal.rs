//! Java: com/megacrit/cardcrawl/monsters/exordium/LouseNormal.java (the red louse)

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{curl_up_power, strength_power};
use crate::site;
use crate::{cov, cov_leaf, rng};

/// `LouseNormal`.
pub struct LouseNormal;

/// The generated id the class registers under (`MonsterId::FuzzyLouseNormal`).
pub const ID: MonsterId = MonsterId::FuzzyLouseNormal;

crate::java_fields! {
    /// J:monsters/exordium/LouseNormal.java:33, 37
    pub struct Fields {
        is_open: bool = "isOpen",
        bite_damage: i32 = "biteDamage",
    }
}

/// `BITE` (:31).
pub const BITE: i8 = 3;
/// `STRENGTHEN` (:32).
pub const STRENGTHEN: i8 = 4;

/// `biteDamage`'s roll (:51-55): `monsterHpRng.random(5, 7)`, from A2 `random(6, 8)`.
const BITE_ROLL: (i32, i32) = (5, 7);
const BITE_ROLL_A2: (i32, i32) = (6, 8);

/// `new LouseNormal(x, y)` (:40-58); the monster joins the current group. `isOpen = true` is a
/// field initialiser (:33); `setHp` draws `monsterHpRng` first, then a **second**
/// `monsterHpRng.random(5, 7)` rolls the bite (:51-55).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let placeholder = MonsterAi::FuzzyLouseNormal(Fields {
        is_open: true,
        bite_damage: 0,
    });
    g.mons.push_new(r, ID, 15, x, placeholder);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 11, 16);
    } else {
        abstract_monster::set_hp(g, r, 10, 15);
    }
    let bite_damage = if g.ascension_level >= 2 {
        rng!(
            g,
            MonsterHpRng.random_range(BITE_ROLL_A2.0, BITE_ROLL_A2.1),
            site!("LouseNormal#<init>")
        )
    } else {
        rng!(
            g,
            MonsterHpRng.random_range(BITE_ROLL.0, BITE_ROLL.1),
            site!("LouseNormal#<init>")
        )
    };
    let mo = g.mons.get_mut(r);
    mo.ai = MonsterAi::FuzzyLouseNormal(Fields {
        is_open: true,
        bite_damage,
    });
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bite_damage));
    r
}

impl MonsterClass for LouseNormal {
    /// Everything the class creates is ported (Curl Up,
    /// Strength, `ChangeStateAction`, and Curl Up's GainBlock and RemoveSpecificPower).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("BITE", BITE), ("STRENGTHEN", STRENGTHEN)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), `getMove` :139-149 in order.
    const AI_LEAVES: &'static [&'static str] = &[
        "lt25_after_two_strengthens_bite",
        "lt25_strengthen",
        "ge25_after_two_bites_strengthen",
        "ge25_bite",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; `lastMove`/`lastTwoMoves`); `takeTurn` always queues the roll and
    /// changes no field the script reads ([`LouseNormal::script_after`] keeps `isOpen` as the game
    /// leaves it). Curl Up closes it and sets no move. Hidden: `biteDamage`, rolled on
    /// `monsterHpRng` at construction, is BITE's base damage (and a field of every outcome).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java: BITE's base damage is `biteDamage`, rolled in the constructor (:51-55) and
    /// shown only by BITE's intent or hit.
    fn rolled_damage(g: &Game) -> Option<crate::monsters::RolledDamage> {
        let (lo, hi) = if g.ascension_level >= 2 {
            BITE_ROLL_A2
        } else {
            BITE_ROLL
        };
        Some(crate::monsters::RolledDamage {
            mv: BITE,
            lo,
            hi,
            slot: 0,
        })
    }

    fn rolled_field(f: &mut Fields) -> Option<&mut i32> {
        Some(&mut f.bite_damage)
    }

    /// Not Java (`crate::move_dist`): the `ChangeStateAction` `takeTurn()` (:71-101) queues before
    /// the roll opens the louse after either move ("OPEN" when a closed louse bites, "REAR" or
    /// "REAR_IDLE" when it strengthens: `changeState` opens it for every name but "CLOSED"); then
    /// the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if matches!(a.next_move, BITE | STRENGTHEN) {
            Self::f_mut(g, m).is_open = true;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:60-69): `ApplyPowerAction(this, this, new CurlUpPower(this,
    /// monsterHpRng.random(3, 7)))`, the three-argument form (stack amount = the power's amount).
    /// The draw comes before the action's constructor (argument order).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let amount = if g.ascension_level >= 17 {
            rng!(
                g,
                MonsterHpRng.random_range(9, 12),
                site!("LouseNormal#usePreBattleAction")
            )
        } else if g.ascension_level >= 7 {
            rng!(
                g,
                MonsterHpRng.random_range(4, 8),
                site!("LouseNormal#usePreBattleAction")
            )
        } else {
            rng!(
                g,
                MonsterHpRng.random_range(3, 7),
                site!("LouseNormal#usePreBattleAction")
            )
        };
        let p = curl_up_power::new(me, amount);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:71-101). BITE opens a closed louse first (`ChangeState("OPEN")` and a Wait);
    /// STRENGTHEN rears (`"REAR"` when closed, `"REAR_IDLE"` when open, each with a Wait), then
    /// gains Strength 3. Then `RollMoveAction`.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BITE => {
                if !Self::f(g, m).is_open {
                    cov!(g, Cov::LouseOpensBeforeBite);
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "OPEN")));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                }
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            STRENGTHEN => {
                if !Self::f(g, m).is_open {
                    cov!(g, Cov::LouseRearClosed);
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "REAR")));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                } else {
                    cov!(g, Cov::LouseRearIdle);
                    add_to_bottom(
                        g,
                        Action::ChangeState(ChangeStateAction::new(m, "REAR_IDLE")),
                    );
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                }
                let amount = if g.ascension_level >= 17 { 4 } else { 3 };
                let p = strength_power::new(me, amount);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:103-123): `"CLOSED"` closes the louse; every other name
    /// (`"OPEN"`, `"REAR_IDLE"`, and the `else` that `"REAR"` takes) opens it. The animations are
    /// cosmetic.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        let open = state_name != "CLOSED";
        Self::f_mut(g, m).is_open = open;
    }

    /// `getMove(num)` (:125-150). The A17 branch (:127-138) is ported literally and verified
    /// by lockstep (the spec's `ascension`).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let bite = g.mons.get(m).damage[0].base;
        if g.ascension_level >= 17 {
            if num < 25 {
                if abstract_monster::last_move(g, m, STRENGTHEN) {
                    abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
                } else {
                    abstract_monster::set_move_named(g, m, STRENGTHEN, Intent::Buff);
                }
            } else if abstract_monster::last_two_moves(g, m, BITE) {
                abstract_monster::set_move_named(g, m, STRENGTHEN, Intent::Buff);
            } else {
                abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
            }
        } else if num < 25 {
            if abstract_monster::last_two_moves(g, m, STRENGTHEN) {
                cov_leaf!(g, ID, 0);
                abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
            } else {
                cov_leaf!(g, ID, 1);
                abstract_monster::set_move_named(g, m, STRENGTHEN, Intent::Buff);
            }
        } else if abstract_monster::last_two_moves(g, m, BITE) {
            cov_leaf!(g, ID, 2);
            abstract_monster::set_move_named(g, m, STRENGTHEN, Intent::Buff);
        } else {
            cov_leaf!(g, ID, 3);
            abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
        }
    }
}
