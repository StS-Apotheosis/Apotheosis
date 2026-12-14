//! Java: com/megacrit/cardcrawl/monsters/exordium/Sentry.java
//!
//! A0 and the A3/A8/A18 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::artifact_power;

/// `Sentry`.
pub struct Sentry;

/// The generated id the class registers under (`MonsterId::Sentry`).
pub const ID: MonsterId = MonsterId::Sentry;

crate::java_fields! {
    /// J:monsters/exordium/Sentry.java:40-44
    pub struct Fields {
        beam_dmg: i32 = "beamDmg",
        dazed_amt: i32 = "dazedAmt",
        first_move: bool = "firstMove",
    }
}

/// `BOLT` (:38).
pub const BOLT: i8 = 3;
/// `BEAM` (:39).
pub const BEAM: i8 = 4;

const LEAF_FIRST_BOLT: usize = 0;
const LEAF_FIRST_BEAM: usize = 1;
const LEAF_BOLT_AFTER_BEAM: usize = 2;
const LEAF_BEAM: usize = 3;

/// `new Sentry(x, y)` (:46-75); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:40-44) run after `super(...)`, before the body: `firstMove =
    // true`; `beamDmg` and `dazedAmt` have none.
    let ai = MonsterAi::Sentry(Fields {
        beam_dmg: 0,
        dazed_amt: 0,
        first_move: true,
    });
    g.mons.push_new(r, ID, 42, x, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 39, 45);
    } else {
        abstract_monster::set_hp(g, r, 38, 42);
    }
    let beam_dmg = if g.ascension_level >= 3 { 10 } else { 9 };
    let dazed_amt = if g.ascension_level >= 18 { 3 } else { 2 };
    let f = Sentry::f_mut(g, r);
    f.beam_dmg = beam_dmg;
    f.dazed_amt = dazed_amt;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), beam_dmg));
    // loadAnimation, the animation's time scale and MathUtils.random() start time, the mixes:
    // cosmetic
    r
}

impl MonsterClass for Sentry {
    /// Everything the class creates (ArtifactPower, Dazed, ApplyPowerAction,
    /// MakeTempCardInDiscardAction, ChangeStateAction, DamageAction, SFXAction, RollMoveAction)
    /// is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("BOLT", BOLT), ("BEAM", BEAM)];

    /// The A0 `getMove` leaves, in source order (:138-152): the first move by the Sentry's list
    /// position (even: BOLT, odd: BEAM), then the alternation.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_even_bolt",
        "first_odd_beam",
        "bolt_after_beam",
        "beam",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move, with no draw: the first by the list position (the screen's; `firstMove` cleared on
    /// every path), then the alternation by `lastMove(BEAM)`; `takeTurn` changes no field and
    /// always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:78-80): 1 Artifact on itself (`new ApplyPowerAction(this, this,
    /// power)`, whose stack amount is the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = artifact_power::new(me, 1);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:83-116). The FAST_MODE branches differ only in the VFX durations.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            BOLT => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                // VFXAction(ShockWaveEffect), FastShakeAction(player)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::FastShake));
                // new Dazed(): the template, held only by the action.
                let tmpl = abstract_card::make_copy(CardId::Dazed, &mut g.ids);
                let c = g.cards.push(tmpl);
                let n = Self::f(g, m).dazed_amt;
                let a = MakeTempCardInDiscardAction::new(c, n);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
            }
            BEAM => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                // VFXAction(BorderFlashEffect), VFXAction(SmallLaserEffect)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                // superFast = FAST_MODE: only skips the follow-up wait, which FAST_MODE skips anyway.
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `damage(info)` (:119-125): `super.damage(info)`, then the "hit" animation: cosmetic.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `changeState(stateName)` (:128-134): "ATTACK" plays the attack animation; nothing a logic
    /// field holds.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:137-153). `lastIndexOf(this)`: the group holds each monster once, so its
    /// list position (the list never shrinks once built).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        let beam_base = g.mons.get(m).damage[0].base;
        if Self::f(g, m).first_move {
            let idx = g.mons.position(m).map_or(-1, |p| p as i32);
            if idx % 2 == 0 {
                cov_leaf!(g, ID, LEAF_FIRST_BOLT);
                abstract_monster::set_move_named(g, m, BOLT, Intent::Debuff);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_BEAM);
                abstract_monster::set_move_dmg(g, m, BEAM, Intent::Attack, beam_base);
            }
            Self::f_mut(g, m).first_move = false;
        } else if abstract_monster::last_move(g, m, BEAM) {
            cov_leaf!(g, ID, LEAF_BOLT_AFTER_BEAM);
            abstract_monster::set_move_named(g, m, BOLT, Intent::Debuff);
        } else {
            cov_leaf!(g, ID, LEAF_BEAM);
            abstract_monster::set_move_dmg(g, m, BEAM, Intent::Attack, beam_base);
        }
    }
}
