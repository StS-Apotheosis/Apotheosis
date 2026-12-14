//! Java: com/megacrit/cardcrawl/monsters/beyond/SnakeDagger.java (M5, track MBE).
//!
//! Reptomancer's daggers: two in the encounter, more from its SPAWN_DAGGER (`reptomancer.rs`).
//! No ascension branch. The first move Wounds, every later one Explodes: 25 damage and its own
//! death through `LoseHPAction(this, this, currentHealth)`.

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, Intent};
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::{rng, site};

/// `SnakeDagger`.
pub struct SnakeDagger;

/// The generated id the class registers under (`MonsterId::Dagger`).
pub const ID: MonsterId = MonsterId::Dagger;

crate::java_fields! {
    /// J:monsters/beyond/SnakeDagger.java:31 (public)
    pub struct Fields {
        first_move: bool = "firstMove",
    }
}

/// `WOUND` (:29).
pub const WOUND: i8 = 1;
/// `EXPLODE` (:30).
pub const EXPLODE: i8 = 2;

const LEAF_FIRST_WOUND: usize = 0;
const LEAF_EXPLODE: usize = 1;

/// `new SnakeDagger(x, y)` (:33-39); the monster joins the current group. One `monsterHpRng`
/// draw: `super(…)`'s max HP argument `monsterHpRng.random(20, 25)`. The DamageInfos: 9, 25,
/// and 25 of type HP_LOSS (never used by `takeTurn`, kept for the dump). `y` is display.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(20, 25),
        site!("SnakeDagger#<init>")
    );
    let ai = MonsterAi::Dagger(Fields { first_move: true });
    g.mons.push_new(r, ID, max_health, x, ai);
    // initializeAnimation() (:41-45): loadAnimation and the idle track's MathUtils.random()
    // time: cosmetic
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), 9));
    mo.damage.push(DamageInfo::normal(Some(me), 25));
    mo.damage
        .push(DamageInfo::new(Some(me), 25, DamageType::HpLoss));
    r
}

impl MonsterClass for SnakeDagger {
    /// Everything the class creates (Wound through MakeTempCardInDiscardAction, LoseHPAction,
    /// ChangeStateAction, DamageAction, RollMoveAction and the Wait placeholder) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("WOUND", WOUND), ("EXPLODE", EXPLODE)];

    /// The A0 `getMove` leaves, in source order (:80-87): the first move, then Explode forever.
    const AI_LEAVES: &'static [&'static str] = &["first_wound", "explode"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `firstMove` (cleared by the first roll: WOUND, then
    /// EXPLODE). `takeTurn` changes no field it reads and queues the roll, but its EXPLODE kills
    /// the dagger first: [`SnakeDagger::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): EXPLODE has no successor (:62: the dagger loses its whole
    /// HP as HP_LOSS, which nothing it can hold reduces, before its `RollMoveAction` runs);
    /// WOUND is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move != EXPLODE {
            crate::move_dist::then_roll(g, m);
        }
    }

    /// `takeTurn()` (:48-66). WOUND: the "ATTACK" state, a Wait, `damage.get(0)` and one Wound
    /// in the discard pile. EXPLODE: the "SUICIDE" state, a Wait, `damage.get(1)`, then
    /// `LoseHPAction(this, this, currentHealth)` (the HP read when the turn is taken). Then the
    /// RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            WOUND => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                let tmpl = abstract_card::make_copy(CardId::Wound, &mut g.ids);
                let c = g.cards.push(tmpl);
                add_to_bottom(
                    g,
                    Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, 1)),
                );
            }
            EXPLODE => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "SUICIDE")));
                // WaitAction(0.4F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let hp = g.mons.get(m).c.hp;
                let a = LoseHPAction::new(Some(me), Some(me), hp);
                add_to_bottom(g, Action::LoseHP(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `damage(info)` (:69-77): `super.damage(info)`, then the "Hurt" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:80-87): Wound (ATTACK_DEBUFF 9) first, then Explode (ATTACK 25).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            cov_leaf!(g, ID, LEAF_FIRST_WOUND);
            abstract_monster::set_move_dmg(g, m, WOUND, Intent::AttackDebuff, 9);
        } else {
            cov_leaf!(g, ID, LEAF_EXPLODE);
            abstract_monster::set_move_dmg(g, m, EXPLODE, Intent::Attack, 25);
        }
    }

    /// `changeState(key)` (:90-100): "ATTACK" and "SUICIDE" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}
}
