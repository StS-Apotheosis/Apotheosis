//! Java: com/megacrit/cardcrawl/actions/common/DiscardAtEndOfTurnAction.java   [CALLS(single)]
//!
//! R-ETHEREAL (DESIGN §4.12): the unseeded `Collections.shuffle(cards)` before the
//! `triggerOnEndOfPlayerTurn` calls (:41-42) is removed; the calls run in left-to-right hand
//! order. No RNG is consumed.

use crate::actions::common::discard_action::DiscardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::unique::restore_retained_cards_action::RestoreRetainedCardsAction;
use crate::actions::{Action, ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::abstract_card;
use crate::characters::abstract_player::has_relic;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::{PowerId, RelicId};
use crate::generated::ui_consts::ACTION_DUR_XFAST;

#[derive(Clone, Debug, PartialEq)]
pub struct DiscardAtEndOfTurnAction {
    pub base: ActionBase,
}

impl DiscardAtEndOfTurnAction {
    /// `new DiscardAtEndOfTurnAction()` (:15-17).
    pub fn new() -> Self {
        DiscardAtEndOfTurnAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                ..ActionBase::default()
            },
        }
    }
}

impl Default for DiscardAtEndOfTurnAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for DiscardAtEndOfTurnAction {
    const CLASS: &'static str = "actions.common.DiscardAtEndOfTurnAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-50).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_XFAST {
            let mut i = 0;
            while i < g.player.hand.len() {
                let e = g.player.hand[i];
                if g.cards[e].retain || g.cards[e].self_retain {
                    g.player.limbo.push(e);
                    g.player.hand.remove(i);
                } else {
                    i += 1;
                }
            }
            add_to_top(
                g,
                Action::RestoreRetainedCards(RestoreRetainedCardsAction::new()),
            );
            if !has_relic(g, RelicId::RunicPyramid)
                && !has_power(g, Creature::Player, PowerId::Equilibrium)
            {
                let temp_size = g.player.hand.len();
                for _ in 0..temp_size {
                    let n = g.player.hand.len() as i32;
                    let a = DiscardAction::new(Creature::Player, None, n, true, true);
                    add_to_top(g, Action::Discard(a));
                }
            }
            // `cards = hand.group.clone()`, in the reusable scratch list (no allocation).
            let mut cards = std::mem::take(&mut g.scratch.cards);
            cards.clear();
            cards.extend_from_slice(&g.player.hand);
            // R-ETHEREAL: Collections.shuffle(cards) removed.
            for &cx in &cards {
                abstract_card::trigger_on_end_of_player_turn(g, cx);
            }
            cards.clear();
            g.scratch.cards = cards;
            self.base.is_done = true;
        }
    }
}
