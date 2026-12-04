//! Java: com/megacrit/cardcrawl/actions/common/DiscardSpecificCardAction.java   [CALLS(first)]
//!
//! Java's `group` is a live `CardGroup` reference, `null` until the first `update` sets it to
//! `player.hand` (:30-32). No Java caller passes a group (the one in scope, UnloadAction, uses
//! the one-argument constructor), so an empty `group` here is Java's `null`, which `update`
//! reads as the hand, the pile it names; the dump shows `null` before the first call and the
//! hand's current contents after it. A group given to `new_2` is held as the stub lays it out
//! (a list of cards, not a live pile): its card leaves whichever of the player's piles holds it.

use crate::actions::ActionType;
use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `DiscardSpecificCardAction` (a leaf action: `Action::DiscardSpecificCard`).
#[derive(Clone, Debug, PartialEq)]
pub struct DiscardSpecificCardAction {
    pub base: ActionBase,
    /// `AbstractCard targetCard` (:11).
    pub target_card: Option<CardRef>,
    /// `CardGroup group` (:12).
    pub group: Vec<CardRef>,
}

impl DiscardSpecificCardAction {
    /// `new DiscardSpecificCardAction(targetCard)` (:14-18).
    pub fn new(target_card: CardRef) -> Self {
        DiscardSpecificCardAction {
            base: ActionBase {
                action_type: Some(ActionType::Discard),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            target_card: Some(target_card),
            group: Vec::new(),
        }
    }

    /// `new DiscardSpecificCardAction(targetCard, group)` (:20-25).
    pub fn new_2(target_card: CardRef, group: Vec<CardRef>) -> Self {
        DiscardSpecificCardAction {
            base: ActionBase {
                action_type: Some(ActionType::Discard),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            target_card: Some(target_card),
            group,
        }
    }

    /// The pile `moveToDiscardPile` runs on, when the group holds the card: the hand for Java's
    /// `null` (:30-32), else the player's pile that holds it (a group given to `new_2`).
    fn group_pile(&self, g: &Game, c: CardRef) -> Option<Pile> {
        if self.group.is_empty() {
            return g.player.hand.contains(&c).then_some(Pile::Hand);
        }
        if !self.group.contains(&c) {
            return None;
        }
        [
            Pile::Hand,
            Pile::Draw,
            Pile::Discard,
            Pile::Exhaust,
            Pile::Limbo,
        ]
        .into_iter()
        .find(|&p| card_group::pile(g, p).contains(&c))
    }
}

impl LeafActionClass for DiscardSpecificCardAction {
    /// Everything it calls (moveToDiscardPile, incrementDiscard, triggerOnManualDiscard) is core.
    const PORTED: bool = true;
}

impl ActionClass for DiscardSpecificCardAction {
    const CLASS: &'static str = "actions.common.DiscardSpecificCardAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 69 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("targetCard", FieldType::Card),
        FieldDecl::new("group", FieldType::Cards),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-42).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            let c = self.target_card.expect("the constructors set targetCard");
            // :30-34: a null group is the hand; `group.contains(targetCard)`
            if let Some(pile) = self.group_pile(g, c) {
                card_group::move_to_discard_pile(g, pile, c); // :35
                game_action_manager::increment_discard(g, false); // :36
                abstract_card::trigger_on_manual_discard(g, c); // :37
            }
        }
        self.base.tick_duration(); // :41
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        let group = if !self.group.is_empty() {
            cx.cards(&self.group)
        } else if self.base.duration == ACTION_DUR_FAST {
            Value::Null // not updated yet: Java's group is still null
        } else {
            cx.cards(&cx.g.player.hand) // :31, `group = player.hand`
        };
        vec![self.target_card.map_or(Value::Null, |c| cx.card(c)), group]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.target_card {
            v(c);
        }
        let group: &[CardRef] = if !self.group.is_empty() {
            &self.group
        } else if self.base.duration == ACTION_DUR_FAST {
            &[]
        } else {
            &g.player.hand
        };
        for &c in group {
            v(c);
        }
    }
}
