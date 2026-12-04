//! Java: com/megacrit/cardcrawl/powers/LoseStrengthPower.java (id "Flex").

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `LoseStrengthPower`.
pub struct LoseStrengthPower;

/// The generated id the class registers under (`PowerId::Flex`).
pub const ID: PowerId = PowerId::Flex;

/// `new LoseStrengthPower(owner, newAmount)` (:15-23).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    p.ty = PowerType::Debuff;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for LoseStrengthPower {
    /// Everything it creates (ApplyPowerAction, StrengthPower, RemoveSpecificPowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:31-35): at the owner's own end of turn (`isPlayer` is
    /// `owner.isPlayer`, J:core/AbstractCreature.java:595-603), whichever side it is on, `-amount`
    /// Strength and then the removal (by id), both at the bottom of the queue.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let s = strength_power::new(owner, -amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, -amount);
        add_to_bottom(g, Action::ApplyPower(a));
        let r = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(r));
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
