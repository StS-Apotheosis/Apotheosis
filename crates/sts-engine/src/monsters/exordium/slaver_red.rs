//! Java: com/megacrit/cardcrawl/monsters/exordium/SlaverRed.java (M1 plan §5 TS-2).
//!
//! A2/A7/A17 branches are ported literally and verified by lockstep at every level (the spec's
//! `ascension`, since 2026-10-01).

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
use crate::powers::{entangle_power, vulnerable_power};

/// `SlaverRed`.
pub struct SlaverRed;

/// The generated id the class registers under (`MonsterId::SlaverRed`).
pub const ID: MonsterId = MonsterId::SlaverRed;

crate::java_fields! {
    /// J:monsters/exordium/SlaverRed.java:37-39, 45-46. `VULN_AMT` is an instance field despite
    /// its name (:39).
    pub struct Fields {
        stab_dmg: i32 = "stabDmg",
        scrape_dmg: i32 = "scrapeDmg",
        vuln_amt: i32 = "VULN_AMT",
        used_entangle: bool = "usedEntangle",
        first_turn: bool = "firstTurn",
    }
}

/// `STAB` (:40).
pub const STAB: i8 = 1;
/// `ENTANGLE` (:41).
pub const ENTANGLE: i8 = 2;
/// `SCRAPE` (:42).
pub const SCRAPE: i8 = 3;

const LEAF_FIRST_TURN_STAB: usize = 0;
const LEAF_ENTANGLE: usize = 1;
const LEAF_STAB_AFTER_ENTANGLE: usize = 2;
const LEAF_SCRAPE: usize = 3;
const LEAF_STAB_AFTER_TWO_SCRAPES: usize = 4;

/// `new SlaverRed(x, y)` (:48-70); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:37-39, :45-46) run after `super(...)`, before the body;
    // `stabDmg` and `scrapeDmg` have none.
    let ai = MonsterAi::SlaverRed(Fields {
        stab_dmg: 0,
        scrape_dmg: 0,
        vuln_amt: 1,
        used_entangle: false,
        first_turn: true,
    });
    g.mons.push_new(r, ID, 50, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 48, 52);
    } else {
        abstract_monster::set_hp(g, r, 46, 50);
    }
    let (stab_dmg, scrape_dmg) = if g.ascension_level >= 2 {
        (14, 9)
    } else {
        (13, 8)
    };
    let f = SlaverRed::f_mut(g, r);
    f.stab_dmg = stab_dmg;
    f.scrape_dmg = scrape_dmg;
    // :69 `this.firstTurn = true` (already its initialiser).
    f.first_turn = true;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), stab_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), scrape_dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:119-126): `MathUtils.random(1)` (unseeded) picks the sound key only; one
/// SFXAction either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for SlaverRed {
    /// Everything the class creates (EntanglePower,
    /// VulnerablePower, ChangeStateAction, DamageAction, ApplyPowerAction, SFXAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("STAB", STAB), ("ENTANGLE", ENTANGLE), ("SCRAPE", SCRAPE)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), in source order (:145-164;
    /// the A17 branch at :153-158 is not an A0 leaf). Three of them yield STAB.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_turn_stab",
        "entangle",
        "stab_after_entangle",
        "scrape",
        "stab_after_two_scrapes",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; `firstTurn`, cleared on every path of the first call, the bands of
    /// `num`, `usedEntangle`, `lastMove`/`lastTwoMoves`); `takeTurn` always queues the roll, and
    /// its ENTANGLE sets `usedEntangle` (when it executes, not when chosen):
    /// [`SlaverRed::script_after`]. No trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): ENTANGLE sets `usedEntangle` (:97); every move is followed
    /// by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == ENTANGLE {
            Self::f_mut(g, m).used_entangle = true;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `takeTurn()` (:73-117).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            STAB => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            ENTANGLE => {
                play_sfx(g);
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "Use Net")));
                // :84-94 the VFXAction(EntangleEffect) is queued only if !Settings.FAST_MODE.
                let p = entangle_power::new(Creature::Player);
                let amount = p.amount;
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
                // :97 set here, in takeTurn (not in getMove).
                Self::f_mut(g, m).used_entangle = true;
            }
            SCRAPE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let vuln_amt = Self::f(g, m).vuln_amt;
                let amt = if g.ascension_level >= 17 {
                    vuln_amt + 1
                } else {
                    vuln_amt
                };
                let p = vulnerable_power::new(g, Creature::Player, amt, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:138-142): swaps the skeleton animation to "idleNoNet" at the same
    /// track time; nothing a logic field holds.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:145-164). `rollMove` has already drawn `num` (`aiRng.random(99)`), so the
    /// first turn's draw is consumed although its value is unused.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let f = Self::f(g, m).clone();
        let stab_base = g.mons.get(m).damage[0].base;
        let scrape_base = g.mons.get(m).damage[1].base;
        if f.first_turn {
            Self::f_mut(g, m).first_turn = false;
            cov_leaf!(g, ID, LEAF_FIRST_TURN_STAB);
            // :148 the field `stabDmg`, not `damage.get(0).base`.
            abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, f.stab_dmg);
        } else if num >= 75 && !f.used_entangle {
            cov_leaf!(g, ID, LEAF_ENTANGLE);
            // setMove(ENTANGLE_NAME, 2, STRONG_DEBUFF): the move name is display text.
            abstract_monster::set_move_named(g, m, ENTANGLE, Intent::StrongDebuff);
        } else if num >= 55 && f.used_entangle && !abstract_monster::last_two_moves(g, m, STAB) {
            cov_leaf!(g, ID, LEAF_STAB_AFTER_ENTANGLE);
            abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
        } else if g.ascension_level >= 17 {
            if !abstract_monster::last_move(g, m, SCRAPE) {
                abstract_monster::set_move_dmg(g, m, SCRAPE, Intent::AttackDebuff, scrape_base);
            } else {
                abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
            }
        } else if !abstract_monster::last_two_moves(g, m, SCRAPE) {
            cov_leaf!(g, ID, LEAF_SCRAPE);
            abstract_monster::set_move_dmg(g, m, SCRAPE, Intent::AttackDebuff, scrape_base);
        } else {
            cov_leaf!(g, ID, LEAF_STAB_AFTER_TWO_SCRAPES);
            abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
        }
    }

    /// `die()` (:167-170): `super.die()`, then `playDeathSfx()` (an unseeded `MathUtils.random(1)`
    /// picking a sound): cosmetic.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}
