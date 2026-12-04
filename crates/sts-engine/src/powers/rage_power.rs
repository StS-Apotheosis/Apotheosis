//! Java: com/megacrit/cardcrawl/powers/RagePower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `RagePower`.
pub struct RagePower;

/// The generated id the class registers under (`PowerId::Rage`).
pub const ID: PowerId = PowerId::Rage;

/// `new RagePower(owner, amount)` (:18-25).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for RagePower {
    /// Everything it creates (GainBlockAction, RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:33-38): an attack gives the player `amount` block, at the
    /// bottom of the queue.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let player = Some(Creature::Player);
            let amount = g.powers[p].amount;
            add_to_bottom(
                g,
                Action::GainBlock(GainBlockAction::new(player, player, amount)),
            );
            // flash: cosmetic
        }
    }

    /// `atEndOfTurn(isPlayer)` (:41-43): at the owner's own end of turn (`isPlayer` is
    /// `owner.isPlayer`, J:core/AbstractCreature.java:595-603), whichever side it is on, the
    /// removal (by id) at the bottom of the queue.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        let owner = g.powers[p].owner;
        let r = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(r));
    }

    // Overrides with no logic to port:
    //   updateDescription (:28-30): text
}
