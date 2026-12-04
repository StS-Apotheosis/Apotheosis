//! Java: com/megacrit/cardcrawl/actions/unique/SetupAction.java   [CALLS(suspend)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::hand_card_select_screen;

/// `SetupAction` (a leaf action: `Action::Setup`).
#[derive(Clone, Debug, PartialEq)]
pub struct SetupAction {
    pub base: ActionBase,
    /// `AbstractPlayer p` (:12).
    pub p: Option<Creature>,
}

impl SetupAction {
    /// `new SetupAction()` (:16-19).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        SetupAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                action_type: Some(ActionType::CardManipulation),
                ..ActionBase::default()
            },
            p: Some(Creature::Player), // :12, `AbstractDungeon.player`
        }
    }
}

impl LeafActionClass for SetupAction {
    /// Everything it calls (the hand select, moveToDeck) is core.
    const PORTED: bool = true;
}

impl ActionClass for SetupAction {
    const CLASS: &'static str = "actions.unique.SetupAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 43 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:22-55).
    ///
    /// The card goes on top of the draw pile through `moveToDeck(c, false)`, whose soul hook
    /// marks its position as known (`crate::know`: the player chose it, and it is the top).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
            } else if g.player.hand.len() == 1 {
                // :27, `hand.getTopCard()`: the last card of the group
                let c = *g.player.hand.last().expect("one card in hand");
                if g.cards[c].cost > 0 {
                    g.cards[c].free_to_play_once = true;
                }
                card_group::move_to_deck(g, Pile::Hand, c, false); // :32
                card_group::refresh_hand_layout(g); // :33
                self.base.is_done = true;
            } else {
                // :36, `open(TEXT[0], 1, false)`: the three-argument overload
                hand_card_select_screen::open(g, 1, false, false, false, false, false);
                self.base.tick_duration();
            }
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                // :41-47, a for-each over selectedCards (its body changes the piles only)
                let mut i = 0;
                while i < g.ui.hand_select.selected.len() {
                    let c = g.ui.hand_select.selected[i];
                    i += 1;
                    if g.cards[c].cost > 0 {
                        g.cards[c].free_to_play_once = true;
                    }
                    card_group::move_to_deck(g, Pile::Hand, c, false);
                }
                card_group::refresh_hand_layout(g); // :49
                g.ui.hand_select.were_cards_retrieved = true;
            }
            self.base.tick_duration(); // :53
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.p)]
    }
}
