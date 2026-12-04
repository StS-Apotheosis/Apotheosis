//! Java: com/megacrit/cardcrawl/powers/watcher/EstablishmentPower.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::establishment_power_action::EstablishmentPowerAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EstablishmentPower`.
pub struct EstablishmentPower;

/// The generated id the class registers under (`PowerId::EstablishmentPower`).
pub const ID: PowerId = PowerId::EstablishmentPower;

/// `new EstablishmentPower(owner, strengthAmount)` (:13-21).
pub fn new(owner: Creature, strength_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = strength_amount;
    // updateDescription, loadRegion: text and images only
    p.priority = 25;
    p
}

impl PowerClass for EstablishmentPower {
    /// Everything it creates (EstablishmentPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:29-32).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // :30 flash: cosmetic
        let amount = g.powers[p].amount;
        add_to_bottom(
            g,
            Action::EstablishmentPower(EstablishmentPowerAction::new(amount)),
        );
    }

    // Overrides with no logic to port:
    //   updateDescription (:24-26): text
}
