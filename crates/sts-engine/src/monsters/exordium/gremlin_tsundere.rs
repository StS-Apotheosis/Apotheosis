//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinTsundere.java. The A2/A7/A17 branches
//! are ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::gain_block_random_monster_action::GainBlockRandomMonsterAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::abstract_monster::{self, ESCAPE};
use crate::monsters::{MonRef, MonsterAi, MonsterClass};

/// `GremlinTsundere`.
pub struct GremlinTsundere;

/// The generated id the class registers under (`MonsterId::GremlinTsundere`).
pub const ID: MonsterId = MonsterId::GremlinTsundere;

crate::java_fields! {
    /// J:monsters/exordium/GremlinTsundere.java:34-35
    pub struct Fields {
        block_amt: i32 = "blockAmt",
        bash_dmg: i32 = "bashDmg",
    }
}

/// `PROTECT` (:36).
pub const PROTECT: i8 = 1;
/// `BASH` (:37).
pub const BASH: i8 = 2;

/// `new GremlinTsundere(x, y)` (:39-63); the monster joins the current group. One
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons.push_new(
        r,
        ID,
        15,
        x,
        MonsterAi::GremlinTsundere(Fields {
            block_amt: 0,
            bash_dmg: 0,
        }),
    );
    // dialogY: text position
    let block_amt = if g.ascension_level >= 17 {
        abstract_monster::set_hp(g, r, 13, 17);
        11
    } else if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 13, 17);
        8
    } else {
        abstract_monster::set_hp(g, r, 12, 15);
        7
    };
    GremlinTsundere::f_mut(g, r).block_amt = block_amt;
    let bash_dmg = if g.ascension_level >= 2 { 8 } else { 6 };
    GremlinTsundere::f_mut(g, r).bash_dmg = bash_dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bash_dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for GremlinTsundere {
    /// Everything it creates (GainBlockRandomMonsterAction, DamageAction, SetMoveAction,
    /// EscapeAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("PROTECT", PROTECT), ("BASH", BASH)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &["PROTECT"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// PROTECT, no draw but the roll's); every later move is `takeTurn`'s own set, without a draw
    /// (PROTECT's `GainBlockRandomMonsterAction` draws its target only), at once or by a
    /// `SetMoveAction` ([`GremlinTsundere::script_after`]). PROTECT reads the other monsters
    /// (those neither dying nor escaping): as they stand when asked. No trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:66-101), with their arguments.
    /// PROTECT: ESCAPE if `escapeNext` (never true: nothing in the jar calls `escapeNext()`), else
    /// PROTECT while another monster is alive (the count of the monsters neither dying nor
    /// escaping, itself included, above 1), else BASH. BASH: BASH (or ESCAPE). ESCAPE: it is gone
    /// (the game sets ESCAPE once more on the escaping gremlin).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            PROTECT => {
                let alive_count = g
                    .mons
                    .list
                    .iter()
                    .filter(|mo| !mo.c.is_dying && !mo.c.is_escaping)
                    .count();
                if g.mons.get(m).escape_next {
                    abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
                } else if alive_count > 1 {
                    abstract_monster::set_move_named(g, m, PROTECT, Intent::Defend);
                } else {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, BASH, Intent::Attack, dmg);
                }
            }
            BASH => {
                if g.mons.get(m).escape_next {
                    abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
                } else {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, BASH, Intent::Attack, dmg);
                }
            }
            _ => {}
        }
    }

    /// `takeTurn()` (:66-101). PROTECT: `GainBlockRandomMonsterAction(this, blockAmt)`, then
    /// (counting the monsters neither dying nor escaping, itself included, when the turn is
    /// taken) ESCAPE if `escapeNext`, else PROTECT again while another one is alive, else BASH
    /// (`setMove` directly). BASH: the attack, then `SetMoveAction` to BASH (or ESCAPE). ESCAPE
    /// (99): the speech bubble (cosmetic), `EscapeAction`, ESCAPE again; unreachable in M2
    /// (`escapeNext` stays false, see the comments at the end of the file).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            PROTECT => {
                let block = Self::f(g, m).block_amt;
                let a = GainBlockRandomMonsterAction::new(Creature::Monster(m), block);
                add_to_bottom(g, Action::GainBlockRandomMonster(a));
                let alive_count = g
                    .mons
                    .list
                    .iter()
                    .filter(|mo| !mo.c.is_dying && !mo.c.is_escaping)
                    .count();
                if g.mons.get(m).escape_next {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                } else if alive_count > 1 {
                    abstract_monster::set_move_named(g, m, PROTECT, Intent::Defend);
                } else {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, BASH, Intent::Attack, dmg);
                }
            }
            BASH => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                if g.mons.get(m).escape_next {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                } else {
                    let dmg = g.mons.get(m).damage[0].base;
                    let a = SetMoveAction::new_dmg(m, BASH, Intent::Attack, dmg);
                    add_to_bottom(g, Action::SetMove(a));
                }
            }
            ESCAPE => {
                // SpeechBubble (effectList): cosmetic
                add_to_bottom(g, Action::Escape(EscapeAction::new(m)));
                let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                add_to_bottom(g, Action::SetMove(a));
            }
            _ => {}
        }
    }

    /// `die()` (:104-106): only `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:117-119): always PROTECT.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        abstract_monster::set_move_named(g, m, PROTECT, Intent::Defend);
    }
}

// `escapeNext()` (:109-114) is not wired: no class in the jar calls `escapeNext()` (GremlinLeader,
// Act 2 and M5, queues `EscapeAction` on its minions directly), so `escapeNext` never becomes
// true. `deathReact()` (:122-128) keeps the base (empty) `MonsterClass::death_react`: its only
// caller is `BanditBear.die()` (Act 2 "Masked Bandits"), which never shares a room with a gremlin.
