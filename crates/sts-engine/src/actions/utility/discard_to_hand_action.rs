//! Java: com/megacrit/cardcrawl/actions/utility/DiscardToHandAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// The hand size at which the card stays in the discard pile (the literal 10, :20).
const HAND_LIMIT: usize = 10;

/// `DiscardToHandAction` (a leaf action: `Action::DiscardToHand`).
#[derive(Clone, Debug, PartialEq)]
pub struct DiscardToHandAction {
    pub base: ActionBase,
    /// `AbstractCard card` (:9).
    pub card: Option<CardRef>,
}

impl DiscardToHandAction {
    /// `new DiscardToHandAction(card)` (:11-15): CARD_MANIPULATION, `ACTION_DUR_FAST`; no
    /// `setValues`.
    pub fn new(card: CardRef) -> Self {
        DiscardToHandAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            card: Some(card),
        }
    }
}

impl LeafActionClass for DiscardToHandAction {
    /// It creates nothing.
    const PORTED: bool = true;
}

impl ActionClass for DiscardToHandAction {
    const CLASS: &'static str = "actions.utility.DiscardToHandAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 108 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-37): a card that is in the discard pile, with the hand below ten, goes
    /// to the hand (`addToHand`, its `applyPowers()`, then out of the discard pile); otherwise
    /// nothing moves. The hand's layout and glow are refreshed either way, and the action is
    /// done on its first call (:36), whatever `tickDuration()` leaves.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            let card = self.card.expect("DiscardToHandAction holds its card");
            if g.player.discard.contains(&card) && g.player.hand.len() < HAND_LIMIT {
                card_group::add_to_hand(g, card);
                // unhover, setAngle, lighten, draw scales: display
                abstract_card::apply_powers(g, card);
                card_group::remove_card(&mut g.player.discard, card);
            }
            card_group::refresh_hand_layout(g);
            // glowCheck(): display
        }
        self.base.tick_duration();
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::opt(self.card, |c| cx.card(c))]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}
