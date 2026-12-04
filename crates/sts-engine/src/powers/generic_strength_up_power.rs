//! Java: com/megacrit/cardcrawl/powers/GenericStrengthUpPower.java (M5, the Orb Walker).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `GenericStrengthUpPower`.
pub struct GenericStrengthUpPower;

/// The generated id the class registers under (`PowerId::GenericStrengthUpPower`).
pub const ID: PowerId = PowerId::GenericStrengthUpPower;

/// `new GenericStrengthUpPower(owner, newName, strAmt)` (:14-21): `amount = strAmt`, the base
/// BUFF and priority. `newName` (the owner's move name, `MOVES[0]`) becomes the power's display
/// `name`: text, not kept. `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature, _new_name: &'static str, str_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = str_amt;
    p
}

impl PowerClass for GenericStrengthUpPower {
    /// Ported in full (M5): everything it queues (StrengthPower through ApplyPowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfRound()` (:29-32): `ApplyPowerAction(owner, owner, new StrengthPower(owner,
    /// amount), amount)` at the bottom; `flash()` is cosmetic.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let s = strength_power::new(owner, amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:24-26): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/GenericStrengthUpPower.java:14-21): `amount = strAmt`, the base BUFF
    /// and priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, "", 3);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, owner, 3, PowerType::Buff, 5)
        );
    }
}
