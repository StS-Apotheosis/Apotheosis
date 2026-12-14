//! Java: com/megacrit/cardcrawl/monsters/city/Byrd.java (M5 track MC).
//!
//! The A2 damage and peck count, A7 HP and A17 Flight are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`). Flight is `powers::flight_power`; its removal
//! grounds the Byrd ("GROUNDED": stunned at once), and a Headbutt sets Go Airborne without a roll.
//! The Byrd encounters place each Byrd's y with an unseeded `MathUtils.random(25, 70)` (V28):
//! `monster_helper` uses the range's start, and both dumps leave these encounters' positions out.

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
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{flight_power, strength_power};
use crate::{rng, site};

/// `Byrd`.
pub struct Byrd;

/// The generated id the class registers under (`MonsterId::Byrd`).
pub const ID: MonsterId = MonsterId::Byrd;

crate::java_fields! {
    /// J:monsters/city/Byrd.java:48-61. `isFlying` is the Byrd's form (shown on screen: flying
    /// or grounded).
    pub struct Fields {
        peck_dmg: i32 = "peckDmg",
        peck_count: i32 = "peckCount",
        swoop_dmg: i32 = "swoopDmg",
        flight_amt: i32 = "flightAmt",
        first_move: bool = "firstMove",
        is_flying: bool = "isFlying",
    }
}

/// `PECK` (:54).
pub const PECK: i8 = 1;
/// `GO_AIRBORNE` (:55).
pub const GO_AIRBORNE: i8 = 2;
/// `SWOOP` (:56).
pub const SWOOP: i8 = 3;
/// `STUNNED` (:57).
pub const STUNNED: i8 = 4;
/// `HEADBUTT` (:58).
pub const HEADBUTT: i8 = 5;
/// `CAW` (:59).
pub const CAW: i8 = 6;

/// The `damage` list's order (:89-91): peck, swoop, headbutt (the literal 3).
const PECK_IDX: usize = 0;
const SWOOP_IDX: usize = 1;
const HEADBUTT_IDX: usize = 2;

const LEAF_FIRST_CAW: usize = 0;
const LEAF_FIRST_PECK: usize = 1;
const LEAF_LT50_SWOOP_AFTER_TWO_PECKS: usize = 2;
const LEAF_LT50_CAW_AFTER_TWO_PECKS: usize = 3;
const LEAF_LT50_PECK: usize = 4;
const LEAF_LT70_CAW_AFTER_SWOOP: usize = 5;
const LEAF_LT70_PECK_AFTER_SWOOP: usize = 6;
const LEAF_LT70_SWOOP: usize = 7;
const LEAF_GE70_SWOOP_AFTER_CAW: usize = 8;
const LEAF_GE70_PECK_AFTER_CAW: usize = 9;
const LEAF_GE70_CAW: usize = 10;
const LEAF_GROUNDED_HEADBUTT: usize = 11;

/// `new Byrd(x, y)` (:65-95); the monster joins the current group. `super(…, 31, …)`; one
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:60-61) run after `super(...)`, before the body: `firstMove` and
    // `isFlying` true; the others have none.
    let ai = MonsterAi::Byrd(Fields {
        peck_dmg: 0,
        peck_count: 0,
        swoop_dmg: 0,
        flight_amt: 0,
        first_move: true,
        is_flying: true,
    });
    g.mons.push_new(r, ID, 31, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 26, 33);
    } else {
        abstract_monster::set_hp(g, r, 25, 31);
    }
    let flight_amt = if g.ascension_level >= 17 { 4 } else { 3 };
    let (peck_dmg, peck_count, swoop_dmg) = if g.ascension_level >= 2 {
        (1, 6, 14)
    } else {
        (1, 5, 12)
    };
    let f = Byrd::f_mut(g, r);
    f.flight_amt = flight_amt;
    f.peck_dmg = peck_dmg;
    f.peck_count = peck_count;
    f.swoop_dmg = swoop_dmg;
    let mo = g.mons.get_mut(r);
    for d in [peck_dmg, swoop_dmg, 3] {
        mo.damage
            .push(DamageInfo::normal(Some(Creature::Monster(r)), d));
    }
    // loadAnimation, the idle_flap track's MathUtils.random() time: cosmetic
    r
}

/// `playRandomBirdSFx()` (:143-145): one SFXAction (its key from the unseeded
/// `MathUtils.random(0, 5)`).
fn play_random_bird_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

/// `ApplyPowerAction(this, this, new FlightPower(this, flightAmt))`, the three-argument form
/// (stack amount = `flightAmt`).
fn apply_flight(g: &mut Game, m: MonRef) {
    let me = Creature::Monster(m);
    let amt = Byrd::f(g, m).flight_amt;
    let p = flight_power::new(me, amt);
    let stack = p.amount;
    let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
    add_to_bottom(g, Action::ApplyPower(a));
}

/// `setMove(1, ATTACK, damage.get(0).base, peckCount, true)`.
fn set_peck(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[PECK_IDX].base;
    let count = Byrd::f(g, m).peck_count;
    abstract_monster::set_move(g, m, PECK, Intent::Attack, base, count, true);
}

/// `setMove(3, ATTACK, damage.get(1).base)`.
fn set_swoop(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[SWOOP_IDX].base;
    abstract_monster::set_move_dmg(g, m, SWOOP, Intent::Attack, base);
}

/// `setMove(6, BUFF)`.
fn set_caw(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, CAW, Intent::Buff);
}

/// `aiRng.randomBoolean(chance)`.
fn ai_chance(g: &mut Game, chance: f32) -> bool {
    rng!(
        g,
        AiRng.random_boolean_chance(chance),
        site!("Byrd#getMove")
    )
}

impl MonsterClass for Byrd {
    /// Everything the class creates (FlightPower, StrengthPower, ApplyPowerAction, DamageAction,
    /// ChangeStateAction, SFXAction, RollMoveAction, the attack, SetAnimation, stun-text and
    /// Talk placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("PECK", PECK),
        ("GO_AIRBORNE", GO_AIRBORNE),
        ("SWOOP", SWOOP),
        ("STUNNED", STUNNED),
        ("HEADBUTT", HEADBUTT),
        ("CAW", CAW),
    ];

    /// The A0 `getMove` leaves, in source order (:170-213). GO_AIRBORNE and STUNNED are never
    /// rolled: a Headbutt's `takeTurn` sets the first, the grounding the second.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_caw",
        "first_peck",
        "lt50_swoop_after_two_pecks",
        "lt50_caw_after_two_pecks",
        "lt50_peck",
        "lt70_caw_after_swoop",
        "lt70_peck_after_swoop",
        "lt70_swoop",
        "ge70_swoop_after_caw",
        "ge70_peck_after_caw",
        "ge70_caw",
        "grounded_headbutt",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws inside
    /// (`randomBoolean(chance)`) and reads the history, `firstMove` (written there, on every
    /// path of the first roll) and `isFlying`. Two other places set a move: HEADBUTT's
    /// `takeTurn` sets GO_AIRBORNE at once and queues no roll, and GO_AIRBORNE's sets `isFlying`
    /// before its roll ([`Byrd::script_after`]); the grounding (`changeState("GROUNDED")`, when
    /// its Flight is removed: STUNNED with its intent at once, `isFlying` false) is a trigger
    /// the player sees. A grounding replaces a move that was never executed, which stays in
    /// the history two entries below the next roll's: the grounded rolls read no history, and
    /// the first flying one reads GO_AIRBORNE and HEADBUTT above it.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what `takeTurn()` (:103-141) changes for the script, and
    /// its own set. GO_AIRBORNE: `isFlying` (:115), then the roll. HEADBUTT: GO_AIRBORNE and no
    /// roll (:132-133). Every other move, STUNNED included (the grounding has cleared `isFlying`
    /// by then: the roll is a HEADBUTT), is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            GO_AIRBORNE => Self::f_mut(g, m).is_flying = true,
            HEADBUTT => {
                abstract_monster::set_move_named(g, m, GO_AIRBORNE, Intent::Unknown);
                return;
            }
            _ => {}
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:98-100): Flight `flightAmt` for itself.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        apply_flight(g, m);
    }

    /// `takeTurn()` (:103-141). PECK: the fast attack, then `peckCount` times an SFXAction and a
    /// DamageAction with `damage.get(0)` (its `superFast` only skips a wait FAST_MODE skips).
    /// GO_AIRBORNE: `isFlying` now, the "FLYING" state and Flight again. SWOOP: the slow attack
    /// and a DamageAction with `damage.get(1)`. STUNNED: the SetAnimation and stun text
    /// placeholders. HEADBUTT: the slow attack, a DamageAction with `damage.get(2)`, then
    /// `setMove(2, UNKNOWN)` and a return without the RollMoveAction. CAW: an SFXAction, a
    /// TalkAction and Strength 1 for itself. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let hit = |g: &mut Game, idx: usize| {
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx },
            );
            add_to_bottom(g, Action::Damage(a));
        };
        match g.mons.get(m).next_move {
            PECK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                // :108 the bound is the field, read once per iteration; nothing in the body
                // changes it.
                let mut i = 0;
                while i < Self::f(g, m).peck_count {
                    play_random_bird_sfx(g);
                    hit(g, PECK_IDX);
                    i += 1;
                }
            }
            GO_AIRBORNE => {
                Self::f_mut(g, m).is_flying = true;
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "FLYING")));
                apply_flight(g, m);
            }
            SWOOP => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                hit(g, SWOOP_IDX);
            }
            STUNNED => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::SetAnimation));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
            }
            HEADBUTT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                hit(g, HEADBUTT_IDX);
                abstract_monster::set_move_named(g, m, GO_AIRBORNE, Intent::Unknown);
                return;
            }
            CAW => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                let p = strength_power::new(me, 1);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:148-167). "FLYING" reloads the flying skeleton and hitbox
    /// (display). "GROUNDED" (Flight's removal): `setMove(4, STUN)` and `createIntent()` at once,
    /// `isFlying` false; the grounded skeleton and hitbox are display.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        if state_name == "GROUNDED" {
            abstract_monster::set_move_named(g, m, STUNNED, Intent::Stun);
            abstract_monster::create_intent(g, m);
            Self::f_mut(g, m).is_flying = false;
        }
    }

    /// `getMove(num)` (:170-213). The first move: Caw with `aiRng.randomBoolean(0.375F)`, else a
    /// Peck. Flying, by `num`: below 50 a Peck, but after two Pecks a Swoop
    /// (`randomBoolean(0.4F)`) or a Caw; below 70 a Swoop, but after a Swoop a Caw
    /// (`randomBoolean(0.375F)`) or a Peck; else a Caw, but after a Caw a Swoop
    /// (`randomBoolean(0.2857F)`) or a Peck. Grounded: a Headbutt.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            if ai_chance(g, 0.375) {
                cov_leaf!(g, ID, LEAF_FIRST_CAW);
                set_caw(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_PECK);
                set_peck(g, m);
            }
        } else if Self::f(g, m).is_flying {
            if num < 50 {
                if abstract_monster::last_two_moves(g, m, PECK) {
                    if ai_chance(g, 0.4) {
                        cov_leaf!(g, ID, LEAF_LT50_SWOOP_AFTER_TWO_PECKS);
                        set_swoop(g, m);
                    } else {
                        cov_leaf!(g, ID, LEAF_LT50_CAW_AFTER_TWO_PECKS);
                        set_caw(g, m);
                    }
                } else {
                    cov_leaf!(g, ID, LEAF_LT50_PECK);
                    set_peck(g, m);
                }
            } else if num < 70 {
                if abstract_monster::last_move(g, m, SWOOP) {
                    if ai_chance(g, 0.375) {
                        cov_leaf!(g, ID, LEAF_LT70_CAW_AFTER_SWOOP);
                        set_caw(g, m);
                    } else {
                        cov_leaf!(g, ID, LEAF_LT70_PECK_AFTER_SWOOP);
                        set_peck(g, m);
                    }
                } else {
                    cov_leaf!(g, ID, LEAF_LT70_SWOOP);
                    set_swoop(g, m);
                }
            } else if abstract_monster::last_move(g, m, CAW) {
                if ai_chance(g, 0.2857) {
                    cov_leaf!(g, ID, LEAF_GE70_SWOOP_AFTER_CAW);
                    set_swoop(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_GE70_PECK_AFTER_CAW);
                    set_peck(g, m);
                }
            } else {
                cov_leaf!(g, ID, LEAF_GE70_CAW);
                set_caw(g, m);
            }
        } else {
            cov_leaf!(g, ID, LEAF_GROUNDED_HEADBUTT);
            let base = g.mons.get(m).damage[HEADBUTT_IDX].base;
            abstract_monster::set_move_dmg(g, m, HEADBUTT, Intent::Attack, base);
        }
    }

    /// `die()` (:216-219): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::has_power;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A 3 Byrds combat at its first decision (the pre-battle actions have run).
    fn byrds(ascension: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::Byrds3);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// Java-cited (J:monsters/city/Byrd.java:65-100): the A0/A2/A7/A17 values; Flight before
    /// the first decision.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, (peck, count, swoop), flight) in [
            (0, 25..=31, (1, 5, 12), 3),
            (2, 25..=31, (1, 6, 14), 3),
            (7, 26..=33, (1, 6, 14), 3),
            (17, 26..=33, (1, 6, 14), 4),
        ] {
            let g = byrds(asc);
            assert_eq!(g.mons.list.len(), 3);
            for mo in &g.mons.list {
                let r = mo.r;
                assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
                let d = &mo.damage;
                assert_eq!((d[0].base, d[1].base, d[2].base), (peck, swoop, 3));
                let f = Byrd::f(&g, r);
                assert_eq!((f.peck_count, f.flight_amt), (count, flight));
                let me = Creature::Monster(r);
                assert!(has_power(&g, me, PowerId::Flight));
                let p = crate::creature::get_power(&g, me, PowerId::Flight).unwrap();
                assert_eq!(g.powers[p].amount, flight);
            }
        }
    }

    /// :148-167, :103-141, :209-211: grounding stuns at once; the stunned Byrd then headbutts
    /// and sets Go Airborne without a roll (no RollMoveAction queued).
    #[test]
    fn grounded_then_headbutt_then_airborne() {
        let mut g = byrds(0);
        let m = g.mons.list[0].r;
        Byrd::change_state(&mut g, m, "GROUNDED");
        let mo = g.mons.get(m);
        assert_eq!((mo.next_move, mo.intent), (STUNNED, Intent::Stun));
        assert!(!Byrd::f(&g, m).is_flying);
        Byrd::get_move(&mut g, m, 99);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HEADBUTT);
        abstract_monster::create_intent(&mut g, m);
        let queued = g.am.actions.len();
        Byrd::take_turn(&mut g, m);
        // The slow attack and the DamageAction, no RollMoveAction.
        assert_eq!(g.am.actions.len(), queued + 2);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, GO_AIRBORNE);
    }
}
