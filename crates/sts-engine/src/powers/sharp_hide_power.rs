//! Java: com/megacrit/cardcrawl/powers/SharpHidePower.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `SharpHidePower`.
pub struct SharpHidePower;

/// The generated id the class registers under (`PowerId::SharpHide`).
pub const ID: PowerId = PowerId::SharpHide;

/// `new SharpHidePower(owner, amount)` (:19-26): the base BUFF, not turn-based.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for SharpHidePower {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:34-43): an attack card (its `type` now) makes a THORNS hit of
    /// `amount` from the owner on the player, at the bottom of the queue (`addToBot`; the
    /// `UseCardAction` constructor runs the monsters' power hooks after the player's powers and
    /// relics, J:actions/utility/UseCardAction.java:61-67). `flash` and the attack effect are
    /// cosmetic.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let owner = g.powers[p].owner;
            let info = DamageInfo::new(Some(owner), g.powers[p].amount, DamageType::Thorns);
            let a = DamageAction::new(g, Some(Creature::Player), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:29-31): text
}
