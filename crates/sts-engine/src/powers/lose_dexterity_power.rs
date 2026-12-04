//! Java: com/megacrit/cardcrawl/powers/LoseDexterityPower.java (id "DexLoss").

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, dexterity_power};

/// `LoseDexterityPower`.
pub struct LoseDexterityPower;

/// The generated id the class registers under (`PowerId::DexLoss`).
pub const ID: PowerId = PowerId::DexLoss;

/// `new LoseDexterityPower(owner, newAmount)` (:13-21).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    p.ty = PowerType::Debuff;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for LoseDexterityPower {
    /// Everything it creates (ApplyPowerAction, DexterityPower, RemoveSpecificPowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:29-33): at the owner's own end of turn, `-amount` Dexterity and
    /// then the removal (by id), both at the bottom of the queue (LoseStrengthPower's shape).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let d = dexterity_power::new(owner, -amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), d, -amount);
        add_to_bottom(g, Action::ApplyPower(a));
        let r = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(r));
    }

    // Overrides with no logic to port:
    //   updateDescription (:24-26): text
}
