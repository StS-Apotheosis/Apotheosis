//! Java: com/megacrit/cardcrawl/powers/HexPower.java (M5 track MC, with Chosen).

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, PowerType};
use crate::generated::ids::{CardId, PowerId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `HexPower`.
pub struct HexPower;

/// The generated id the class registers under (`PowerId::Hex`).
pub const ID: PowerId = PowerId::Hex;

/// `new HexPower(owner, amount)` (:17-25): a DEBUFF (priority 5, not turn-based).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // description, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for HexPower {
    /// Everything it creates (Dazed, MakeTempCardInDrawPileAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:28-33): any card that is not an ATTACK (a skill, a power, a
    /// status or curse played through Medical Kit or Blue Candle) shuffles `amount` new Dazed
    /// into the draw pile (`randomSpot` and `autoPosition` true), at the bottom of the queue.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() != CardType::Attack {
            // flash: cosmetic
            let dazed = abstract_card::make_copy(CardId::Dazed, &mut g.ids);
            let dazed = g.cards.push(dazed);
            let amount = g.powers[p].amount;
            let a = MakeTempCardInDrawPileAction::new4(dazed, amount, true, true);
            add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
        }
    }
}
