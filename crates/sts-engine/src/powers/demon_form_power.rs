//! Java: com/megacrit/cardcrawl/powers/DemonFormPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `DemonFormPower`.
pub struct DemonFormPower;

/// The generated id the class registers under (`PowerId::DemonForm`).
pub const ID: PowerId = PowerId::DemonForm;

/// `new DemonFormPower(owner, strengthAmount)` (:12-19).
pub fn new(owner: Creature, strength_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = strength_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for DemonFormPower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:27-30).
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let s = strength_power::new(owner, amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:22-24): text
}
