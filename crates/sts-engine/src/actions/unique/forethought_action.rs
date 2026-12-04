//! Java: com/megacrit/cardcrawl/actions/unique/ForethoughtAction.java   [CALLS(suspend)]
//!
//! Forethought: hand cards to the bottom of the draw pile, each costing more than 0 made free to
//! play once. Unupgraded: one card (the only one without a screen); upgraded (`chooseAny`): any
//! number on the hand select, zero included.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::hand_card_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct ForethoughtAction {
    pub base: ActionBase,
    /// `p` (`AbstractDungeon.player`, the field initialiser, :12).
    pub p: Creature,
    pub choose_any: bool,
}

impl ForethoughtAction {
    /// `new ForethoughtAction(upgraded)` (:17-21): `ACTION_DUR_FAST`, CARD_MANIPULATION.
    pub fn new(upgraded: bool) -> Self {
        ForethoughtAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                action_type: Some(ActionType::CardManipulation),
                ..ActionBase::default()
            },
            p: Creature::Player,
            choose_any: upgraded,
        }
    }
}

impl ActionClass for ForethoughtAction {
    const CLASS: &'static str = "actions.unique.ForethoughtAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("chooseAny", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-62).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
            } else if g.player.hand.len() == 1 && !self.choose_any {
                // :28-36 `hand.getTopCard()`: the last card.
                let c = *g.player.hand.last().expect("one card");
                if g.cards[c].cost > 0 {
                    g.cards[c].free_to_play_once = true;
                }
                card_group::move_to_bottom_of_deck(g, Pile::Hand, c);
                card_group::refresh_hand_layout(g);
                self.base.is_done = true;
            } else {
                // TEXT[0]: text
                if !self.choose_any {
                    // `open(msg, 1, false)` → `open(msg, 1, false, false)` (J:screens/select/
                    // HandCardSelectScreen.java:597-599).
                    hand_card_select_screen::open(g, 1, false, false, false, false, false);
                } else {
                    // `open(msg, 99, true, true)` (:573-595).
                    hand_card_select_screen::open(g, 99, true, true, false, false, false);
                }
                self.base.tick_duration();
            }
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                // :48-54, a for-each over selectedCards (its body changes the piles only).
                let mut i = 0;
                while i < g.ui.hand_select.selected.len() {
                    let c = g.ui.hand_select.selected[i];
                    i += 1;
                    if g.cards[c].cost > 0 {
                        g.cards[c].free_to_play_once = true;
                    }
                    card_group::move_to_bottom_of_deck(g, Pile::Hand, c);
                }
                card_group::refresh_hand_layout(g);
                g.ui.hand_select.were_cards_retrieved = true;
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p)), Value::Bool(self.choose_any)]
    }
}
