//! Java: com/megacrit/cardcrawl/monsters/exordium/LouseDefensive.java (the green louse)

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{curl_up_power, weak_power};
use crate::site;
use crate::{cov, cov_leaf, rng};

/// `LouseDefensive`.
pub struct LouseDefensive;

/// The generated id the class registers under (`MonsterId::FuzzyLouseDefensive`).
pub const ID: MonsterId = MonsterId::FuzzyLouseDefensive;

crate::java_fields! {
    /// J:monsters/exordium/LouseDefensive.java:36, 40 (`biteDamage` is final)
    pub struct Fields {
        is_open: bool = "isOpen",
        bite_damage: i32 = "biteDamage",
    }
}

/// `BITE` (:34).
pub const BITE: i8 = 3;
/// `WEAKEN` (:35).
pub const WEAKEN: i8 = 4;

/// `biteDamage`'s roll (:54-58): `monsterHpRng.random(5, 7)`, from A2 `random(6, 8)`.
const BITE_ROLL: (i32, i32) = (5, 7);
const BITE_ROLL_A2: (i32, i32) = (6, 8);

/// `new LouseDefensive(x, y)` (:43-61); the monster joins the current group. `isOpen = true` is
/// a field initialiser (:36); `setHp` draws `monsterHpRng` first, then a **second**
/// `monsterHpRng.random(5, 7)` rolls the (final) bite (:54-58).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let placeholder = MonsterAi::FuzzyLouseDefensive(Fields {
        is_open: true,
        bite_damage: 0,
    });
    g.mons.push_new(r, ID, 17, x, placeholder);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 12, 18);
    } else {
        abstract_monster::set_hp(g, r, 11, 17);
    }
    let bite_damage = if g.ascension_level >= 2 {
        rng!(
            g,
            MonsterHpRng.random_range(BITE_ROLL_A2.0, BITE_ROLL_A2.1),
            site!("LouseDefensive#<init>")
        )
    } else {
        rng!(
            g,
            MonsterHpRng.random_range(BITE_ROLL.0, BITE_ROLL.1),
            site!("LouseDefensive#<init>")
        )
    };
    let mo = g.mons.get_mut(r);
    mo.ai = MonsterAi::FuzzyLouseDefensive(Fields {
        is_open: true,
        bite_damage,
    });
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bite_damage));
    r
}

impl MonsterClass for LouseDefensive {
    /// Everything the class creates is ported (Curl Up,
    /// Weak, `ChangeStateAction`, and Curl Up's GainBlock and RemoveSpecificPower).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("BITE", BITE), ("WEAKEN", WEAKEN)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), `getMove` :144-154 in order.
    const AI_LEAVES: &'static [&'static str] = &[
        "lt25_after_two_weakens_bite",
        "lt25_weaken",
        "ge25_after_two_bites_weaken",
        "ge25_bite",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; `lastMove`/`lastTwoMoves`); `takeTurn` always queues the roll and
    /// changes no field the script reads ([`LouseDefensive::script_after`] keeps `isOpen` as the
    /// game leaves it). Curl Up closes it and sets no move. Hidden: `biteDamage`, rolled on
    /// `monsterHpRng` at construction, is BITE's base damage (and a field of every outcome).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java: BITE's base damage is `biteDamage`, rolled in the constructor (:54-58) and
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

    /// Not Java (`crate::move_dist`): the `ChangeStateAction` `takeTurn()` (:74-106) queues before
    /// the roll opens the louse after either move ("OPEN" when a closed louse bites, "REAR" or
    /// "REAR_IDLE" when it weakens: `changeState` opens it for every name but "CLOSED"); then the
    /// roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if matches!(a.next_move, BITE | WEAKEN) {
            Self::f_mut(g, m).is_open = true;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:63-72): `ApplyPowerAction(this, this, new CurlUpPower(this,
    /// monsterHpRng.random(3, 7)))`, the three-argument form (stack amount = the power's amount).
    /// The draw comes before the action's constructor (argument order).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let amount = if g.ascension_level >= 17 {
            rng!(
                g,
                MonsterHpRng.random_range(9, 12),
                site!("LouseDefensive#usePreBattleAction")
            )
        } else if g.ascension_level >= 7 {
            rng!(
                g,
                MonsterHpRng.random_range(4, 8),
                site!("LouseDefensive#usePreBattleAction")
            )
        } else {
            rng!(
                g,
                MonsterHpRng.random_range(3, 7),
                site!("LouseDefensive#usePreBattleAction")
            )
        };
        let p = curl_up_power::new(me, amount);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:74-106). BITE opens a closed louse first (`ChangeState("OPEN")` and a Wait).
    /// WEAKEN rears (`"REAR"` when closed, `"REAR_IDLE"` when open), and **in both branches** queues
    /// a Wait, an `SFXAction` and a `VFXAction(WebEffect)` placeholder (no FAST_MODE guard here),
    /// then `ApplyPowerAction(player, this, new WeakPower(player, 2, true), 2)`. Then
    /// `RollMoveAction`.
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
            WEAKEN => {
                // SFXAction("ATTACK_MAGIC_FAST_3", MathUtils.random(0.88F, 0.92F), true) and
                // VFXAction(new WebEffect(...)): the pitch and the effect are cosmetic.
                if !Self::f(g, m).is_open {
                    cov!(g, Cov::LouseRearClosed);
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "REAR")));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                } else {
                    cov!(g, Cov::LouseRearIdle);
                    add_to_bottom(
                        g,
                        Action::ChangeState(ChangeStateAction::new(m, "REAR_IDLE")),
                    );
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                }
                let p = weak_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:108-128): `"CLOSED"` closes the louse; every other name
    /// (`"OPEN"`, `"REAR_IDLE"`, and the `else` that `"REAR"` takes) opens it. The animations are
    /// cosmetic.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        let open = state_name != "CLOSED";
        Self::f_mut(g, m).is_open = open;
    }

    /// `getMove(num)` (:130-155). The A17 branch (:132-143) is ported literally and verified
    /// by lockstep (the spec's `ascension`).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let bite = g.mons.get(m).damage[0].base;
        if g.ascension_level >= 17 {
            if num < 25 {
                if abstract_monster::last_move(g, m, WEAKEN) {
                    abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
                } else {
                    abstract_monster::set_move_named(g, m, WEAKEN, Intent::Debuff);
                }
            } else if abstract_monster::last_two_moves(g, m, BITE) {
                abstract_monster::set_move_named(g, m, WEAKEN, Intent::Debuff);
            } else {
                abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
            }
        } else if num < 25 {
            if abstract_monster::last_two_moves(g, m, WEAKEN) {
                cov_leaf!(g, ID, 0);
                abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
            } else {
                cov_leaf!(g, ID, 1);
                abstract_monster::set_move_named(g, m, WEAKEN, Intent::Debuff);
            }
        } else if abstract_monster::last_two_moves(g, m, BITE) {
            cov_leaf!(g, ID, 2);
            abstract_monster::set_move_named(g, m, WEAKEN, Intent::Debuff);
        } else {
            cov_leaf!(g, ID, 3);
            abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
        }
    }
}
