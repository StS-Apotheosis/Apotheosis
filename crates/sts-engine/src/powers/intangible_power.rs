//! Java: com/megacrit/cardcrawl/powers/IntangiblePower.java
//!
//! The monsters' Intangible (Nemesis, Act 3): no Act-1 monster applies it, so no campaign reaches
//! it; ported for completeness with track X (M3) and pinned by `tests/it/m3_colorless.rs`.
//! `AbstractMonster.damage` caps the damage of a monster holding `IntangiblePlayer`, not this
//! power (J:monsters/AbstractMonster.java:615); Nemesis's own `damage` override caps for this one
//! (M5). `AbstractCreature`'s poison-number check (J:core/AbstractCreature.java:1025) is health
//! bar rendering.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `IntangiblePower`.
pub struct IntangiblePower;

/// The generated id the class registers under (`PowerId::Intangible`).
pub const ID: PowerId = PowerId::Intangible;

crate::java_fields! {
    /// J:powers/IntangiblePower.java:15
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new IntangiblePower(owner, turns)` (:17-26): a BUFF (the default type), priority 75,
/// `justApplied` true.
pub fn new(owner: Creature, turns: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = turns;
    // updateDescription, loadRegion: text and images only
    p.priority = 75;
    p.data = PowerData::Intangible(Fields { just_applied: true });
    p
}

impl PowerClass for IntangiblePower {
    /// It creates ReducePowerAction and RemoveSpecificPowerAction, both ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atDamageFinalReceive(damage, type)` (:34-40): at most 1, of any type.
    fn at_damage_final_receive(_g: &Game, _p: PowerRef, damage: f32, _ty: DamageType) -> f32 {
        if damage > 1.0 { 1.0 } else { damage }
    }

    /// `atEndOfTurn(isPlayer)` (:48-59): the first end of turn only clears `justApplied`; later
    /// ones remove the power (by id) at amount 0, else reduce it by one, at the bottom.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
        } else {
            // flash: cosmetic
            let owner = g.powers[p].owner;
            if g.powers[p].amount == 0 {
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            } else {
                let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
                add_to_bottom(g, Action::ReducePower(a));
            }
        }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:29-31): sound
    //   updateDescription (:43-45): text
}
