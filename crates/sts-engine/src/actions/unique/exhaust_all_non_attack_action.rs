//! Java: com/megacrit/cardcrawl/actions/unique/ExhaustAllNonAttackAction.java   [CALLS(single)]

use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::Pile;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct ExhaustAllNonAttackAction {
    pub base: ActionBase,
    pub starting_duration: f32,
}

impl ExhaustAllNonAttackAction {
    /// `new ExhaustAllNonAttackAction()` (:13-17).
    pub fn new() -> Self {
        let starting_duration = ACTION_DUR_FAST;
        ExhaustAllNonAttackAction {
            base: ActionBase {
                action_type: Some(ActionType::Wait),
                duration: starting_duration,
                ..ActionBase::default()
            },
            starting_duration,
        }
    }
}

impl Default for ExhaustAllNonAttackAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for ExhaustAllNonAttackAction {
    const CLASS: &'static str = "actions.unique.ExhaustAllNonAttackAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("startingDuration", FieldType::Float)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-33): every non-attack in hand, left to right, puts its
    /// `ExhaustSpecificCardAction` on top. There is no `tickDuration`: the first call ends it.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.starting_duration {
            // An enhanced-for over `hand.group`; the body only queues.
            let mut i = 0;
            while i < g.player.hand.len() {
                let cme_len = g.player.hand.len();
                let c = g.player.hand[i];
                if g.cards[c].card_type() != CardType::Attack {
                    let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
                    add_to_top(g, Action::ExhaustSpecificCard(a));
                }
                i += 1;
                crate::cme_guard!(cme_len, g.player.hand.len(), i);
            }
            self.base.is_done = true;
            // THE_PACT achievement (exhaustPile.size() >= 20): not modelled
        }
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::f32(self.starting_duration)]
    }
}
