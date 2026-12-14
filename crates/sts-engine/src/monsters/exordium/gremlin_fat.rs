//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinFat.java. The A2/A7/A17 branches are
//! ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::abstract_monster::{self, ESCAPE};
use crate::monsters::{MonRef, MonsterAi, MonsterClass};
use crate::powers::{frail_power, weak_power};

/// `GremlinFat`.
pub struct GremlinFat;

/// The generated id the class registers under (`MonsterId::GremlinFat`).
pub const ID: MonsterId = MonsterId::GremlinFat;

/// `BLUNT` (:36).
pub const BLUNT: i8 = 2;

/// `new GremlinFat(x, y)` (:38-56); the monster joins the current group. One `monsterHpRng`
/// draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons
        .push_new(r, ID, 17, x, MonsterAi::GremlinFat(NoFields {}));
    // dialogY: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 14, 18);
    } else {
        abstract_monster::set_hp(g, r, 13, 17);
    }
    let dmg = if g.ascension_level >= 2 { 5 } else { 4 };
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:85-94): one `SFXAction` at the bottom, its key picked by the unseeded
/// `MathUtils.random(2)` (the key is not kept).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for GremlinFat {
    /// Everything it creates (Weak and Frail through ApplyPowerAction, DamageAction,
    /// RollMoveAction, SetMoveAction, EscapeAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("BLUNT", BLUNT)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &["BLUNT"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only roll (always BLUNT,
    /// no draw but the roll's); `takeTurn`'s BLUNT queues the roll unless `escapeNext` (never
    /// true: nothing in the jar calls `escapeNext()`), and ESCAPE has no successor
    /// ([`GremlinFat::script_after`]). No trigger sets a move (a Gremlin Leader's death makes its
    /// minions escape without setting one).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:59-83). BLUNT: ESCAPE (a
    /// `SetMoveAction`) if `escapeNext`, else the roll. ESCAPE: it is gone (the game sets ESCAPE
    /// once more on the escaping gremlin).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == BLUNT {
            if g.mons.get(m).escape_next {
                abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
            } else {
                crate::move_dist::then_roll(g, m);
            }
        }
    }

    /// `takeTurn()` (:59-83). BLUNT: the attack, Weak 1 on the player (and Frail 1 at A17), then
    /// ESCAPE if `escapeNext` else `RollMoveAction`. ESCAPE (99): the talky speech bubble is
    /// cosmetic; `EscapeAction`, then ESCAPE again. `escapeNext` stays false in Act 1 (see the
    /// comments at the end of the file), so ESCAPE is unreachable in M2.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BLUNT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                if g.ascension_level >= 17 {
                    let p = frail_power::new(Creature::Player, 1, true);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
                if g.mons.get(m).escape_next {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                } else {
                    add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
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

    /// `die()` (:108-111): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:122-124): always BLUNT.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let dmg = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, BLUNT, Intent::AttackDebuff, dmg);
    }
}

// `escapeNext()` (:114-119) is not wired: no class in the jar calls `escapeNext()` (GremlinLeader,
// Act 2 and M5, queues `EscapeAction` on its minions directly), so `escapeNext` never becomes
// true. `deathReact()` (:127-133) keeps the base (empty) `MonsterClass::death_react`: its only
// caller is `BanditBear.die()` (Act 2 "Masked Bandits"), which never shares a room with a gremlin.
