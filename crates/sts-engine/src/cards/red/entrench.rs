//! Java: com/megacrit/cardcrawl/cards/red/Entrench.java

use crate::actions::Action;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::unique::double_your_block_action::DoubleYourBlockAction;
use crate::actions::utility::exhaust_all_ethereal_action::ExhaustAllEtherealAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Entrench`.
pub struct Entrench;

/// The generated id the class registers under (`CardId::Entrench`).
pub const ID: CardId = CardId::Entrench;

// `new Entrench()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Entrench {
    /// Everything it creates (DoubleYourBlockAction, ExhaustAllEtherealAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let a = DoubleYourBlockAction::new(Some(Creature::Player));
        add_to_bottom(g, Action::DoubleYourBlock(a));
    }

    /// `triggerOnEndOfPlayerTurn()` (:35-37): not ethereal itself, it exhausts every ethereal
    /// card still in hand when its action runs (no `super` call).
    fn trigger_on_end_of_player_turn(g: &mut Game, _c: CardRef) {
        add_to_top(
            g,
            Action::ExhaustAllEthereal(ExhaustAllEtherealAction::new()),
        );
    }

    /// `upgrade()` (:40-47); the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
