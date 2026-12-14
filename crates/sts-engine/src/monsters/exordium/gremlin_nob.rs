//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinNob.java
//!
//! A0 and the A3/A8/A18 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{anger_power, vulnerable_power};

/// `GremlinNob`.
pub struct GremlinNob;

/// The generated id the class registers under (`MonsterId::GremlinNob`).
pub const ID: MonsterId = MonsterId::GremlinNob;

crate::java_fields! {
    /// J:monsters/exordium/GremlinNob.java:36-43
    pub struct Fields {
        bash_dmg: i32 = "bashDmg",
        rush_dmg: i32 = "rushDmg",
        used_bellow: bool = "usedBellow",
        can_vuln: bool = "canVuln",
    }
}

/// `BULL_RUSH` (:38).
pub const BULL_RUSH: i8 = 1;
/// `SKULL_BASH` (:39).
pub const SKULL_BASH: i8 = 2;
/// `BELLOW` (:40).
pub const BELLOW: i8 = 3;

const LEAF_BELLOW: usize = 0;
const LEAF_SKULL_BASH_ROLL: usize = 1;
const LEAF_SKULL_BASH_AFTER_TWO_RUSHES: usize = 2;
const LEAF_BULL_RUSH: usize = 3;

/// `new GremlinNob(x, y)` (:45-47) = `this(x, y, true)`.
pub fn new(g: &mut Game, x: f32, y: f32) -> MonRef {
    new_2(g, x, y, true)
}

/// `new GremlinNob(x, y, setVuln)` (:49-75); the monster joins the current group. The game only
/// ever calls it with `setVuln = true` (through the two-argument form: "Gremlin Nob", "Colosseum
/// Nobs").
pub fn new_2(g: &mut Game, x: f32, _y: f32, set_vuln: bool) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:36-43) run after `super(...)`, before the body: `usedBellow =
    // false`; the others have none.
    let ai = MonsterAi::GremlinNob(Fields {
        bash_dmg: 0,
        rush_dmg: 0,
        used_bellow: false,
        can_vuln: false,
    });
    g.mons.push_new(r, ID, 86, x, ai);
    // intentOffsetX, dialogX/Y: display
    g.mons.get_mut(r).ty = EnemyType::Elite;
    GremlinNob::f_mut(g, r).can_vuln = set_vuln;
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 85, 90);
    } else {
        abstract_monster::set_hp(g, r, 82, 86);
    }
    let (bash_dmg, rush_dmg) = if g.ascension_level >= 3 {
        (8, 16)
    } else {
        (6, 14)
    };
    let f = GremlinNob::f_mut(g, r);
    f.bash_dmg = bash_dmg;
    f.rush_dmg = rush_dmg;
    // damage[0] = rushDmg (BULL_RUSH), damage[1] = bashDmg (SKULL_BASH).
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), rush_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bash_dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:107-116): `MathUtils.random(2)` (unseeded) picks the sound key only; one
/// SFXAction either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

/// SKULL_BASH as `getMove` sets it: with its name and ATTACK_DEBUFF when `canVuln`, else a plain
/// ATTACK (:127-131 and the three copies). The name is display text.
fn set_skull_bash(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    if GremlinNob::f(g, m).can_vuln {
        abstract_monster::set_move_dmg(g, m, SKULL_BASH, Intent::AttackDebuff, base);
    } else {
        abstract_monster::set_move_dmg(g, m, SKULL_BASH, Intent::Attack, base);
    }
}

fn set_bull_rush(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, BULL_RUSH, Intent::Attack, base);
}

impl MonsterClass for GremlinNob {
    /// Everything the class creates (AngerPower, VulnerablePower, DamageAction,
    /// ApplyPowerAction, SFXAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BULL_RUSH", BULL_RUSH),
        ("SKULL_BASH", SKULL_BASH),
        ("BELLOW", BELLOW),
    ];

    /// The A0 `getMove` leaves, in source order (:120-122, :148-165; the A18 branch at :124-146
    /// is not an A0 leaf). A leaf's SKULL_BASH is the ATTACK_DEBUFF one when `canVuln`, which it
    /// always is in the game.
    const AI_LEAVES: &'static [&'static str] = &[
        "bellow",
        "lt33_skull_bash",
        "after_two_rushes_skull_bash",
        "bull_rush",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw: the first call's BELLOW, which sets `usedBellow` on every path; then
    /// the bands of `num` below A18, `lastMove`/`lastMoveBefore`/`lastTwoMoves` at A18);
    /// `takeTurn` changes no field it reads and always queues the roll: the default
    /// `script_after`. Anger sets no move.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:78-105).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BULL_RUSH => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            SKULL_BASH => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                if Self::f(g, m).can_vuln {
                    let p = vulnerable_power::new(g, Creature::Player, 2, true);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
            }
            BELLOW => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                let amt = if g.ascension_level >= 18 { 3 } else { 2 };
                let p = anger_power::new(me, amt);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:119-166). The first call is always BELLOW; `num` is drawn either way.
    /// The branches that both set SKULL_BASH are kept apart as Java writes them.
    #[allow(clippy::if_same_then_else)]
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if !Self::f(g, m).used_bellow {
            Self::f_mut(g, m).used_bellow = true;
            cov_leaf!(g, ID, LEAF_BELLOW);
            abstract_monster::set_move_named(g, m, BELLOW, Intent::Buff);
        } else if g.ascension_level >= 18 {
            // :124-146
            if !abstract_monster::last_move(g, m, SKULL_BASH)
                && !abstract_monster::last_move_before(g, m, SKULL_BASH)
            {
                set_skull_bash(g, m);
            } else if abstract_monster::last_two_moves(g, m, BULL_RUSH) {
                set_skull_bash(g, m);
            } else {
                set_bull_rush(g, m);
            }
        } else if num < 33 {
            cov_leaf!(g, ID, LEAF_SKULL_BASH_ROLL);
            set_skull_bash(g, m);
        } else if abstract_monster::last_two_moves(g, m, BULL_RUSH) {
            cov_leaf!(g, ID, LEAF_SKULL_BASH_AFTER_TWO_RUSHES);
            set_skull_bash(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_BULL_RUSH);
            set_bull_rush(g, m);
        }
    }
}
