//! Java: com/megacrit/cardcrawl/powers/BiasPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, focus_power};

/// `BiasPower`.
pub struct BiasPower;

/// The generated id the class registers under (`PowerId::Bias`).
pub const ID: PowerId = PowerId::Bias;

/// `new BiasPower(owner, setAmount)` (:14-22).
pub fn new(owner: Creature, set_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = set_amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for BiasPower {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:25-28).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let focus = focus_power::new(owner, -amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), focus, -amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `stackPower(stackAmount)` (:31-34).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: display
        g.powers[p].amount += stack_amount;
    }

    // Overrides with no logic to port:
    //   updateDescription (:37-39): text
}
