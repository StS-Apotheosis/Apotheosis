//! Java: com/megacrit/cardcrawl/monsters/exordium/SpikeSlime_L.java. The A2/A7/A17 branches are
//! ported literally and verified by lockstep (the spec's `ascension`). The split, its trigger and
//! the tail of `die()` are the same code as AcidSlime_L's ([`acid_slime_l::split`] and friends).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::exordium::{acid_slime_l, spike_slime_m};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{frail_power, split_power};

/// `SpikeSlimeL`.
pub struct SpikeSlimeL;

/// The generated id the class registers under (`MonsterId::SpikeSlimeL`).
pub const ID: MonsterId = MonsterId::SpikeSlimeL;

crate::java_fields! {
    /// J:monsters/exordium/SpikeSlime_L.java:51-53. `saveX` places the split's children (their
    /// `drawX` decides where `SpawnMonsterAction` inserts them); `saveY` only feeds their `y`.
    pub struct Fields {
        save_x: f32 = "saveX",
        save_y: f32 = "saveY",
        split_triggered: bool = "splitTriggered",
    }
}

/// `FLAME_TACKLE` (:46).
pub const FLAME_TACKLE: i8 = 1;
/// `SPLIT` (:47).
pub const SPLIT: i8 = 3;
/// `FRAIL_LICK` (:48).
pub const FRAIL_LICK: i8 = 4;

/// `new SpikeSlime_L(x, y)` (:55-62): `this(x, y, 0, 70)`, then `setHp` (one `monsterHpRng`
/// draw). The monster joins the current group.
pub fn new(g: &mut Game, x: f32, y: f32) -> MonRef {
    let r = new_2(g, x, y, 0, 70);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 67, 73);
    } else {
        abstract_monster::set_hp(g, r, 64, 70);
    }
    r
}

/// `new SpikeSlime_L(x, y, poisonAmount, newHealth)` (:64-82): the form Slime Boss's split calls
/// directly. `SplitPower` goes straight into `powers` (no `ApplyPowerAction`). The monster joins
/// the current group.
pub fn new_2(g: &mut Game, x: f32, y: f32, poison_amount: i32, new_health: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    // super(..., ignoreBlights = true): the Endless blight is out of scope either way.
    let ai = MonsterAi::SpikeSlimeL(Fields {
        save_x: x,
        save_y: y,
        split_triggered: false,
    });
    g.mons.push_new(r, ID, new_health, x, ai);
    let dmg = if g.ascension_level >= 2 { 18 } else { 16 };
    let me = Creature::Monster(r);
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(me), dmg));
    let p = g.powers.alloc(split_power::new(me));
    g.mons.get_mut(r).c.powers.push(p);
    if poison_amount >= 1 {
        // this.powers.add(new PoisonPower(this, this, poisonAmount)): no caller passes poison.
        crate::content_missing(g, "SpikeSlime_L with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for SpikeSlimeL {
    /// Everything it creates (SplitPower, Frail through ApplyPowerAction, Slimed through
    /// MakeTempCardInDiscardAction, the split's actions and its two SpikeSlime_M) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("FLAME_TACKLE", FLAME_TACKLE),
        ("SPLIT", SPLIT),
        ("FRAIL_LICK", FRAIL_LICK),
    ];

    /// The A0 `getMove` leaves (:154-165), named like SpikeSlime_M's (no draws besides
    /// `rollMove`'s `random(99)`).
    const AI_LEAVES: &'static [&'static str] = &[
        "lt30_TACKLE",
        "lt30_after2TACKLE_LICK",
        "ge30_LICK",
        "ge30_after2LICK_TACKLE",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` reads the history and draws
    /// nothing but the roll's; `takeTurn` changes no field it reads and queues the roll after
    /// every move, SPLIT included, but after SPLIT the slime is dead (its `SuicideAction` runs
    /// first, and the roll sets a move on the dead slime): no successor
    /// ([`SpikeSlimeL::script_after`]). The split's trigger (`damage`, at half HP: SPLIT with its
    /// intent at once, then a `SetMoveAction`) is public, as AcidSlime_L's.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): SPLIT has no successor (:96-113: the slime dies before the
    /// roll that follows the switch); every other move is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move != SPLIT {
            crate::move_dist::then_roll(g, m);
        }
    }

    /// `takeTurn()` (:86-126). FLAME_TACKLE: the attack, `damage[0]`, two Slimed in the discard
    /// pile (then falls through to `case 2: default: break`). SPLIT: the split
    /// ([`acid_slime_l::split`]) and `setMove(SPLIT)`. FRAIL_LICK: Frail 2 on the player. After
    /// the switch, whatever the move (SPLIT and unknown moves included), `RollMoveAction`: a split
    /// slime still rolls a move (one `aiRng` draw) after its `SuicideAction`.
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
                let a = MakeTempCardInDiscardAction::new(c, 2);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
            }
            SPLIT => {
                let (x, y) = (Self::f(g, m).save_x, Self::f(g, m).save_y);
                let xs = [x - 134.0, x + 134.0];
                acid_slime_l::split(g, m, |g, k, hp| spike_slime_m::new_with(g, xs[k], y, 0, hp));
                abstract_monster::set_move_named(g, m, SPLIT, Intent::Unknown);
            }
            FRAIL_LICK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let amount = if g.ascension_level >= 17 { 3 } else { 2 };
                let p = frail_power::new(Creature::Player, amount, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `damage(info)` (:129-138): `super.damage(info)`, then the split trigger
    /// ([`acid_slime_l::split_trigger`]).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        if acid_slime_l::split_trigger(g, m, SPLIT, Self::f(g, m).split_triggered) {
            Self::f_mut(g, m).split_triggered = true;
        }
    }

    /// `getMove(num)` (:141-165), no draws.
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

    /// `die()` (:168-182): `super.die()`, then [`acid_slime_l::die_after_super`].
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        acid_slime_l::die_after_super(g, m);
    }

    /// Not Java: SPLIT's two SpikeSlime_M (:103-111).
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::SpikeSlimeM, MonsterId::SpikeSlimeM]
    }
}
