//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinThief.java. The A2/A7 branches are
//! ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::abstract_monster::{self, ESCAPE};
use crate::monsters::{MonRef, MonsterAi, MonsterClass};

/// `GremlinThief`.
pub struct GremlinThief;

/// The generated id the class registers under (`MonsterId::GremlinThief`).
pub const ID: MonsterId = MonsterId::GremlinThief;

crate::java_fields! {
    /// J:monsters/exordium/GremlinThief.java:32
    pub struct Fields {
        thief_damage: i32 = "thiefDamage",
    }
}

/// `PUNCTURE` (:27).
pub const PUNCTURE: i8 = 1;

/// `new GremlinThief(x, y)` (:34-53); the monster joins the current group. One `monsterHpRng`
/// draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons.push_new(
        r,
        ID,
        14,
        x,
        MonsterAi::GremlinThief(Fields { thief_damage: 0 }),
    );
    // dialogY: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 11, 15);
    } else {
        abstract_monster::set_hp(g, r, 10, 14);
    }
    let thief_damage = if g.ascension_level >= 2 { 10 } else { 9 };
    GremlinThief::f_mut(g, r).thief_damage = thief_damage;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), thief_damage));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:76-83): one `SFXAction` at the bottom, its key picked by the unseeded
/// `MathUtils.random(1)` (the key is not kept).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for GremlinThief {
    /// Everything it creates (DamageAction, SetMoveAction, EscapeAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("PUNCTURE", PUNCTURE)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &["PUNCTURE"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// PUNCTURE, no draw but the roll's); every later move is `takeTurn`'s own set by a
    /// `SetMoveAction`, without a draw ([`GremlinThief::script_after`]). No trigger sets a move (a
    /// Gremlin Leader's death makes its minions escape without setting one).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:56-74). PUNCTURE: PUNCTURE with
    /// `thiefDamage`, or ESCAPE if `escapeNext` (never true: nothing in the jar calls
    /// `escapeNext()`). ESCAPE: it is gone (the game sets ESCAPE once more on the escaping
    /// gremlin).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == PUNCTURE {
            if !g.mons.get(m).escape_next {
                let dmg = Self::f(g, m).thief_damage;
                abstract_monster::set_move_dmg(g, m, PUNCTURE, Intent::Attack, dmg);
            } else {
                abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
            }
        }
    }

    /// `takeTurn()` (:56-74). PUNCTURE: the attack, then `SetMoveAction` to PUNCTURE with
    /// `thiefDamage` (or ESCAPE if `escapeNext`). ESCAPE (99): `playSfx`, the speech bubble
    /// (cosmetic), `EscapeAction`, ESCAPE again; unreachable in M2 (`escapeNext` stays false,
    /// see the comments at the end of the file).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            PUNCTURE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                if !g.mons.get(m).escape_next {
                    let dmg = Self::f(g, m).thief_damage;
                    let a = SetMoveAction::new_dmg(m, PUNCTURE, Intent::Attack, dmg);
                    add_to_bottom(g, Action::SetMove(a));
                } else {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                }
            }
            ESCAPE => {
                play_sfx(g);
                // SpeechBubble (effectList): cosmetic
                add_to_bottom(g, Action::Escape(EscapeAction::new(m)));
                let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                add_to_bottom(g, Action::SetMove(a));
            }
            _ => {}
        }
    }

    /// `die()` (:97-100): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:111-113): always PUNCTURE.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let dmg = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, PUNCTURE, Intent::Attack, dmg);
    }
}

// `escapeNext()` (:103-108) is not wired: no class in the jar calls `escapeNext()` (GremlinLeader,
// Act 2 and M5, queues `EscapeAction` on its minions directly), so `escapeNext` never becomes
// true. `deathReact()` (:116-122) keeps the base (empty) `MonsterClass::death_react`: its only
// caller is `BanditBear.die()` (Act 2 "Masked Bandits"), which never shares a room with a gremlin.
