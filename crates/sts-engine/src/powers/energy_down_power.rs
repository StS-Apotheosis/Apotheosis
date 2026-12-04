//! Java: com/megacrit/cardcrawl/powers/watcher/EnergyDownPower.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::lose_energy_action::LoseEnergyAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EnergyDownPower`.
pub struct EnergyDownPower;

/// The generated id the class registers under (`PowerId::EnergyDownPower`).
pub const ID: PowerId = PowerId::EnergyDownPower;

/// `new EnergyDownPower(owner, amount, isFasting)` (:14-27).
pub fn new(owner: Creature, amount: i32, _is_fasting: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion (:20-24 isFasting picks the image): text and images only
    p.ty = PowerType::Debuff;
    p
}

/// `new EnergyDownPower(owner, amount)` (:29-31).
pub fn new_2(owner: Creature, amount: i32) -> Power {
    new(owner, amount, false)
}

impl PowerClass for EnergyDownPower {
    /// Everything it creates (LoseEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:52-55).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let amount = g.powers[p].amount;
        add_to_bottom(g, Action::LoseEnergy(LoseEnergyAction::new(amount)));
        // :54 flash: cosmetic
    }

    // Overrides with no logic to port:
    //   updateDescription (:34-49): text
}
