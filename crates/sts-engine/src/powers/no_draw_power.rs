//! Java: com/megacrit/cardcrawl/powers/NoDrawPower.java. Its effect (no draws while it is on
//! the player) is `DrawCardAction`'s check; `ApplyPowerAction` refuses a second one.

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `NoDrawPower`.
pub struct NoDrawPower;

/// The generated id the class registers under (`PowerId::NoDraw`).
pub const ID: PowerId = PowerId::NoDraw;

/// `new NoDrawPower(owner)` (:14-22).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.ty = PowerType::Debuff;
    p.amount = -1;
    // description, loadRegion: text and images only
    p
}

impl PowerClass for NoDrawPower {
    /// Everything it creates (RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:25-29): at the player's end of turn, the removal (by id) at the
    /// bottom of the queue.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player {
            let owner = g.powers[p].owner;
            let r = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(r));
        }
    }
}
