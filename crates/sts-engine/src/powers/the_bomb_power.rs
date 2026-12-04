//! Java: com/megacrit/cardcrawl/powers/TheBombPower.java
//!
//! **Each object has its own id:** `"TheBomb" + bombIdOffset`, a static counter incremented by
//! every constructor (:22-23) for the life of the JVM, so no two bombs share an id and they never
//! stack. The engine keeps one [`PowerId::TheBomb`] and compares bomb ids by object identity
//! instead (`powers::java_id_equals`, ApplyPowerAction's stacking loop); the canonical dump
//! writes `"TheBomb"` for every bomb on both sides (canonical_state.md §9.2). Nothing else
//! compares a bomb's id: its own reductions name the object (`ReducePowerAction(owner, owner,
//! this, 1)`), and no `hasPower`/`getPower` asks for a bomb.

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `TheBombPower`.
pub struct TheBombPower;

/// The generated id the class registers under (`PowerId::TheBomb`).
pub const ID: PowerId = PowerId::TheBomb;

crate::java_fields! {
    /// J:powers/TheBombPower.java:17
    pub struct Fields {
        damage: i32 = "damage",
    }
}

/// `new TheBombPower(owner, turns, damage)` (:20-29). `ID = "TheBomb" + bombIdOffset++`: the
/// module docs.
pub fn new(owner: Creature, turns: i32, damage: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = turns;
    p.data = PowerData::TheBomb(Fields { damage });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for TheBombPower {
    /// Everything it creates (ReducePowerAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfTurn(isPlayer)` (:32-43): unless every monster is basically dead, a reduction of
    /// this object by one at the bottom, and, when `amount` is 1 now (before that reduction
    /// runs: the one that removes it), a pure THORNS `damage` hit on every monster with a null
    /// source after it.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        if !monster_group::are_monsters_basically_dead(g) {
            let owner = g.powers[p].owner;
            let a = ReducePowerAction::by_instance(Some(owner), Some(owner), p, 1);
            add_to_bottom(g, Action::ReducePower(a));
            if g.powers[p].amount == 1 {
                let damage = Self::f(g, p).damage;
                let matrix = create_damage_matrix(g, damage, true);
                // AttackEffect.FIRE: cosmetic
                let a = DamageAllEnemiesAction::new(None, Some(matrix), DamageType::Thorns, false);
                add_to_bottom(g, Action::DamageAllEnemies(a));
            }
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:46-52): text
}
