//! Java: com/megacrit/cardcrawl/cards/purple/DeusExMachina.java

use crate::actions::Action;
use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::card_group::Pile;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DeusExMachina`.
pub struct DeusExMachina;

/// The generated id the class registers under (`CardId::DeusExMachina`).
pub const ID: CardId = CardId::DeusExMachina;

// `new DeusExMachina()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DeusExMachina {
    /// Everything it creates (MakeTempCardInHandAction, Miracle, ExhaustSpecificCardAction) is
    /// ported.
    const PORTED: bool = true;

    /// `triggerWhenDrawn()` (:36-39).
    fn trigger_when_drawn(g: &mut Game, c: CardRef) {
        // :37 `new MakeTempCardInHandAction(new Miracle(), this.magicNumber)`, on top
        let magic = g.cards[c].magic;
        let miracle = abstract_card::new_card(g, CardId::Miracle);
        let miracle = g.cards.push(miracle);
        let a = MakeTempCardInHandAction::new(g, miracle, magic);
        add_to_top(g, Action::MakeTempCardInHand(a));
        // :38 `new ExhaustSpecificCardAction(this, player.hand)`, on top of the first
        let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
        add_to_top(g, Action::ExhaustSpecificCard(a));
    }

    /// `use(p, m)` (:42-43).
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `canUse(p, m)` (:46-48).
    fn can_use(_g: &Game, _c: CardRef, _m: Option<MonRef>) -> bool {
        false
    }

    /// `upgrade()` (:51-56).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:59-61): the constructor (`new`)
}
