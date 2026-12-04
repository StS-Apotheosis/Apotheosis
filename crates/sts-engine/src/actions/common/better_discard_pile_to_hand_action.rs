//! Java: com/megacrit/cardcrawl/actions/common/BetterDiscardPileToHandAction.java   [CALLS(suspend)]
//!
//! Return discard-pile cards to the hand (Liquid Memories): the whole pile at once when it holds
//! no more than `numberOfCards` (and the pick is not optional), a pick on the grid otherwise. The
//! grid opens on the discard pile itself (it can cancel, but combat never shows the cancel
//! button); its picks close it, and this action reads the selection in the next pass (DESIGN
//! §4.10). With `setCost` every returned card costs `newCost` this turn.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::grid_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct BetterDiscardPileToHandAction {
    pub base: ActionBase,
    /// `player`: `AbstractDungeon.player`.
    pub player: Creature,
    pub number_of_cards: i32,
    pub optional: bool,
    pub new_cost: i32,
    pub set_cost: bool,
}

impl BetterDiscardPileToHandAction {
    /// `new BetterDiscardPileToHandAction(numberOfCards, optional)` (:22-29); the one-argument
    /// form (:31-33) is `optional = false`. No `setValues`.
    pub fn new(number_of_cards: i32, optional: bool) -> Self {
        BetterDiscardPileToHandAction {
            base: Self::base(),
            player: Creature::Player,
            number_of_cards,
            optional,
            new_cost: 0,
            set_cost: false,
        }
    }

    /// `new BetterDiscardPileToHandAction(numberOfCards, newCost)` (:35-43): not optional, every
    /// returned card's cost for the turn set to `newCost`.
    pub fn with_cost(number_of_cards: i32, new_cost: i32) -> Self {
        BetterDiscardPileToHandAction {
            base: Self::base(),
            player: Creature::Player,
            number_of_cards,
            optional: false,
            new_cost,
            set_cost: true,
        }
    }

    fn base() -> ActionBase {
        ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            start_duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        }
    }

    /// The per-card block both branches run (:53-62, :85-94): into the hand unless it holds 10
    /// (`addToHand`, the cost for the turn, `discardPile.removeCard`), then `applyPowers` whether
    /// it moved or not (`lighten`, `unhover`: display).
    fn to_hand(&self, g: &mut Game, c: CardRef) {
        if g.player.hand.len() < 10 {
            card_group::add_to_hand(g, c);
            if self.set_cost {
                abstract_card::set_cost_for_turn(&mut g.cards[c], self.new_cost);
            }
            card_group::remove_card(&mut g.player.discard, c);
        }
        abstract_card::apply_powers(g, c);
    }
}

impl ActionClass for BetterDiscardPileToHandAction {
    const CLASS: &'static str = "actions.common.BetterDiscardPileToHandAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("player", FieldType::Creature),
        FieldDecl::new("numberOfCards", FieldType::Int),
        FieldDecl::new("optional", FieldType::Bool),
        FieldDecl::new("newCost", FieldType::Int),
        FieldDecl::new("setCost", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:45-117).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            if !g.player.discard.is_empty() && self.number_of_cards > 0 {
                if g.player.discard.len() as i32 <= self.number_of_cards && !self.optional {
                    // :50-66: `cardsToMove`, a copy of the pile; a for-each over the copy.
                    let mut cards = std::mem::take(&mut g.scratch.cards);
                    cards.clear();
                    cards.extend_from_slice(&g.player.discard);
                    for &c in &cards {
                        self.to_hand(g, c);
                    }
                    cards.clear();
                    g.scratch.cards = cards;
                    self.base.is_done = true;
                } else {
                    // :68-78: every overload here is `open(discardPile, numberOfCards, tip,
                    // false)` (canCancel true, no button in combat) or, optional, the any-number
                    // grid.
                    if self.optional {
                        grid_select_screen::open_any_number(
                            g,
                            Pile::Discard,
                            self.number_of_cards,
                            true,
                        );
                    } else {
                        grid_select_screen::open(
                            g,
                            Pile::Discard,
                            self.number_of_cards,
                            false,
                            false,
                            true,
                            false,
                        );
                    }
                    self.base.tick_duration();
                }
            } else {
                self.base.is_done = true;
            }
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :84-94, a for-each over selectedCards (its body changes the piles only)
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    self.to_hand(g, c);
                }
                // :96-100 the discard pile's unhover and target position: display
                g.ui.grid.selected.clear();
                card_group::refresh_hand_layout(g);
            }
            self.base.tick_duration();
            if self.base.is_done {
                // :105-109, a for-each over the hand
                let mut i = 0;
                while i < g.player.hand.len() {
                    let c = g.player.hand[i];
                    abstract_card::apply_powers(g, c);
                    i += 1;
                }
            }
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.player)),
            Value::Int(self.number_of_cards as i64),
            Value::Bool(self.optional),
            Value::Int(self.new_cost as i64),
            Value::Bool(self.set_cost),
        ]
    }
}
