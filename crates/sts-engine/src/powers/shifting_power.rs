//! Java: com/megacrit/cardcrawl/powers/ShiftingPower.java (M5, the Transient).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, gain_strength_power, strength_power};

/// `ShiftingPower`.
pub struct ShiftingPower;

/// The generated id the class registers under (`PowerId::Shifting`).
pub const ID: PowerId = PowerId::Shifting;

/// `new ShiftingPower(owner)` (:15-22): the base amount (-1), BUFF and priority,
/// `isPostActionPower = true`; `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.is_post_action_power = true;
    p
}

impl PowerClass for ShiftingPower {
    /// Ported in full (M5): everything it queues (StrengthPower, GainStrengthPower through
    /// ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttacked(info, damageAmount)` (:25-36): with `damageAmount > 0` (any damage type),
    /// `addToTop` Strength `-damageAmount`, then, unless the owner has Artifact, `addToTop`
    /// GainStrength `damageAmount` (so it runs first); `flash()` is cosmetic. Returns
    /// `damageAmount` unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, _info: &DamageInfo, damage_amount: i32) -> i32 {
        if damage_amount > 0 {
            let owner = g.powers[p].owner;
            let s = strength_power::new(owner, -damage_amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, -damage_amount);
            add_to_top(g, Action::ApplyPower(a));
            if !has_power(g, owner, PowerId::Artifact) {
                let gs = gain_strength_power::new(owner, damage_amount);
                let a = ApplyPowerAction::new(g, Some(owner), Some(owner), gs, damage_amount);
                add_to_top(g, Action::ApplyPower(a));
            }
        }
        damage_amount
    }

    // Overrides with no logic to port:
    //   updateDescription (:39-41): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/ShiftingPower.java:15-22): amount -1, BUFF, priority 5,
    /// `isPostActionPower`.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner);
        assert_eq!(
            (p.id, p.amount, p.ty, p.priority, p.is_post_action_power),
            (ID, -1, PowerType::Buff, 5, true)
        );
    }
}
