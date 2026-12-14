//! Java: com/megacrit/cardcrawl/monsters/exordium/SpikeSlime_M.java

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
use crate::powers::frail_power;
use crate::rooms::RoomClass;

/// `SpikeSlimeM`.
pub struct SpikeSlimeM;

/// The generated id the class registers under (`MonsterId::SpikeSlimeM`).
pub const ID: MonsterId = MonsterId::SpikeSlimeM;

/// `FLAME_TACKLE` (:36).
pub const FLAME_TACKLE: i8 = 1;
/// `FRAIL_LICK` (:37).
pub const FRAIL_LICK: i8 = 4;

/// `new SpikeSlime_M(x, y)` (:40-47): `this(x, y, 0, 32)`, then `setHp`. The monster joins the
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

/// `new SpikeSlime_M(x, y, poisonAmount, newHealth)` (:49-64), the form a Large slime's split
/// calls directly (with poison 0, the large slime's current HP); `new` calls it with `(0, 32)`.
pub fn new_with(g: &mut Game, x: f32, _y: f32, poison_amount: i32, new_health: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    // super(..., ignoreBlights = true): the Endless blight is out of scope either way.
    g.mons
        .push_new(r, ID, new_health, x, MonsterAi::SpikeSlimeM(NoFields {}));
    let dmg = if g.ascension_level >= 2 { 10 } else { 8 };
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    if poison_amount >= 1 {
        // `this.powers.add(new PoisonPower(this, this, poisonAmount))`: unreachable, every Java
        // caller passes 0 (PoisonPower's module docs), and PoisonPower is ported but not flipped.
        crate::content_missing(g, "SpikeSlime_M with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for SpikeSlimeM {
    /// Everything it creates (FrailPower through
    /// ApplyPowerAction, Slimed through MakeTempCardInDiscardAction and its
    /// ShowCardAndAddToDiscardEffect, DamageAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("FLAME_TACKLE", FLAME_TACKLE), ("FRAIL_LICK", FRAIL_LICK)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), `getMove` :97-107 (no
    /// draws besides `rollMove`'s `random(99)`).
    const AI_LEAVES: &'static [&'static str] = &[
        "lt30_TACKLE",
        "lt30_after2TACKLE_LICK",
        "ge30_LICK",
        "ge30_after2LICK_TACKLE",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; the bands of `num`, `lastMove`/`lastTwoMoves`); the class has no field,
    /// and `takeTurn` always queues the roll: the default `script_after`. No trigger sets a move
    /// (a large slime's split child rolls at its spawn, like any spawn).
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:67-81): the `RollMoveAction` after the switch, whatever the move.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            FLAME_TACKLE => {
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
            }
            FRAIL_LICK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let p = frail_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:84-108). The A17 branch (:85-96) is ported literally and verified
    /// by lockstep (the spec's `ascension`).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let base = g.mons.get(m).damage[0].base;
        let set_tackle = |g: &mut Game| {
            abstract_monster::set_move_dmg(g, m, FLAME_TACKLE, Intent::AttackDebuff, base);
        };
        let set_lick = |g: &mut Game| {
            abstract_monster::set_move_named(g, m, FRAIL_LICK, Intent::Debuff);
        };
        if g.ascension_level >= 17 {
            if num < 30 {
                if abstract_monster::last_two_moves(g, m, FLAME_TACKLE) {
                    set_lick(g);
                } else {
                    set_tackle(g);
                }
            } else if abstract_monster::last_move(g, m, FRAIL_LICK) {
                set_tackle(g);
            } else {
                set_lick(g);
            }
        } else if num < 30 {
            if abstract_monster::last_two_moves(g, m, FLAME_TACKLE) {
                cov_leaf!(g, ID, 1);
                set_lick(g);
            } else {
                cov_leaf!(g, ID, 0);
                set_tackle(g);
            }
        } else if abstract_monster::last_two_moves(g, m, FRAIL_LICK) {
            cov_leaf!(g, ID, 3);
            set_tackle(g);
        } else {
            cov_leaf!(g, ID, 2);
            set_lick(g);
        }
    }

    /// `die()` (:111-118): `super.die()`, then, once the group is basically dead in a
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
