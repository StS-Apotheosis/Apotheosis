//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinWarrior.java. The A2/A7/A17 branches
//! are ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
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
use crate::powers::angry_power;

/// `GremlinWarrior`.
pub struct GremlinWarrior;

/// The generated id the class registers under (`MonsterId::GremlinWarrior`).
pub const ID: MonsterId = MonsterId::GremlinWarrior;

/// `SCRATCH` (:29).
pub const SCRATCH: i8 = 1;

/// `new GremlinWarrior(x, y)` (:35-53); the monster joins the current group. One `monsterHpRng`
/// draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons
        .push_new(r, ID, 24, x, MonsterAi::GremlinWarrior(NoFields {}));
    // dialogY: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 21, 25);
    } else {
        abstract_monster::set_hp(g, r, 20, 24);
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

impl MonsterClass for GremlinWarrior {
    /// Everything it creates (AngryPower and its Strength through ApplyPowerAction,
    /// DamageAction, SetMoveAction, EscapeAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("SCRATCH", SCRATCH)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &["SCRATCH"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// SCRATCH, no draw but the roll's); every later move is `takeTurn`'s own set by a
    /// `SetMoveAction`, without a draw ([`GremlinWarrior::script_after`]). No trigger sets a move
    /// (Angry gains Strength; a Gremlin Leader's death makes its minions escape without setting
    /// one).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:65-83). SCRATCH: SCRATCH, or
    /// ESCAPE if `escapeNext` (never true: nothing in the jar calls `escapeNext()`). ESCAPE: it is
    /// gone (the game sets ESCAPE once more on the escaping gremlin).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == SCRATCH {
            if g.mons.get(m).escape_next {
                abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
            } else {
                let dmg = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, SCRATCH, Intent::Attack, dmg);
            }
        }
    }

    /// `usePreBattleAction()` (:56-62): `ApplyPowerAction(this, this, new AngryPower(this, 1))`
    /// (2 at A17), the three-argument form (stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let amount = if g.ascension_level >= 17 { 2 } else { 1 };
        let p = angry_power::new(me, amount);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:65-83). SCRATCH: the attack, then `SetMoveAction` to SCRATCH (or ESCAPE if
    /// `escapeNext`). ESCAPE (99): `playSfx`, the speech bubble (cosmetic), `EscapeAction`,
    /// ESCAPE again; unreachable in M2 (`escapeNext` stays false, see the comments at the end
    /// of the file).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            SCRATCH => {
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
                    let a = SetMoveAction::new_dmg(m, SCRATCH, Intent::Attack, dmg);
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

    /// `die()` (:106-109): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:120-122): always SCRATCH.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let dmg = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, SCRATCH, Intent::Attack, dmg);
    }
}

// `escapeNext()` (:112-117) is not wired: no class in the jar calls `escapeNext()` (GremlinLeader,
// Act 2 and M5, queues `EscapeAction` on its minions directly), so `escapeNext` never becomes
// true. `deathReact()` (:125-131) keeps the base (empty) `MonsterClass::death_react`: its only
// caller is `BanditBear.die()` (Act 2 "Masked Bandits"), which never shares a room with a gremlin.
