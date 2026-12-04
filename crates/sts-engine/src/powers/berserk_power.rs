//! Java: com/megacrit/cardcrawl/powers/BerserkPower.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BerserkPower`.
pub struct BerserkPower;

/// The generated id the class registers under (`PowerId::Berserk`).
pub const ID: PowerId = PowerId::Berserk;

/// `new BerserkPower(owner, amount)` (:13-20).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BerserkPower {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:36-39).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let amount = g.powers[p].amount;
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(amount)));
        // flash: cosmetic
    }

    // Overrides with no logic to port:
    //   updateDescription (:23-33): text
}
