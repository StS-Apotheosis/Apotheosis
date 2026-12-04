//! Java: com/megacrit/cardcrawl/actions/utility/ExhaustAllEtherealAction.java   [CALLS(single)]

use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::card_group::Pile;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct ExhaustAllEtherealAction {
    pub base: ActionBase,
}

impl ExhaustAllEtherealAction {
    /// `new ExhaustAllEtherealAction()` (:9-11).
    pub fn new() -> Self {
        ExhaustAllEtherealAction {
            base: ActionBase {
                action_type: Some(ActionType::Wait),
                ..ActionBase::default()
            },
        }
    }
}

impl Default for ExhaustAllEtherealAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for ExhaustAllEtherealAction {
    const CLASS: &'static str = "actions.utility.ExhaustAllEtherealAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:13-22): each ethereal card in hand, left to right, puts its
    /// `ExhaustSpecificCardAction` on top, so they run right to left.
    fn update(&mut self, g: &mut Game) {
        // An enhanced-for over `hand.group`; the body only queues.
        let mut i = 0;
        while i < g.player.hand.len() {
            let cme_len = g.player.hand.len();
            let c = g.player.hand[i];
            if g.cards[c].is_ethereal {
                let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
                add_to_top(g, Action::ExhaustSpecificCard(a));
            }
            i += 1;
            crate::cme_guard!(cme_len, g.player.hand.len(), i);
        }
        self.base.is_done = true;
    }
}
