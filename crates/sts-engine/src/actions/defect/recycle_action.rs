//! Java: com/megacrit/cardcrawl/actions/defect/RecycleAction.java   [CALLS(suspend)]

use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::hand_card_select_screen;

/// `RecycleAction` (a leaf action: `Action::Recycle`).
#[derive(Clone, Debug, PartialEq)]
pub struct RecycleAction {
    pub base: ActionBase,
    /// `AbstractPlayer p` (:16).
    pub p: Option<Creature>,
}

impl RecycleAction {
    /// `new RecycleAction()` (:18-22).
    /// CARD_MANIPULATION, `p = AbstractDungeon.player`, `ACTION_DUR_FAST` (no `setValues`;
    /// `startDuration` stays 0).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        RecycleAction {
            base,
            p: Some(Creature::Player),
        }
    }
}

/// The energy for card `c` (:30-34, :45-49): all of `EnergyPanel.getCurrentEnergy()` (`totalCount`,
/// the player being non-null in combat) for an X-cost card (`costForTurn == -1`), else its
/// `costForTurn` when positive; a `GainEnergyAction` at the top.
fn gain_cost(g: &mut Game, c: CardRef) {
    let cost = g.cards[c].cost_for_turn;
    if cost == -1 {
        let e = g.player.energy;
        add_to_top(g, Action::GainEnergy(GainEnergyAction::new(e)));
    } else if cost > 0 {
        add_to_top(g, Action::GainEnergy(GainEnergyAction::new(cost)));
    }
}

impl LeafActionClass for RecycleAction {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for RecycleAction {
    const CLASS: &'static str = "actions.defect.RecycleAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 65 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-60).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
            } else if g.player.hand.len() == 1 {
                // :30-37 `hand.getBottomCard()` (`group.get(0)`, J:cards/CardGroup.java:528-530)
                let c = g.player.hand[0];
                gain_cost(g, c);
                card_group::move_to_exhaust_pile(g, Pile::Hand, c);
                self.base.tick_duration();
            } else {
                // :39 `open(TEXT[0], 1, false)` → `open(msg, 1, false, false)`
                // (J:screens/select/HandCardSelectScreen.java:597-599)
                hand_card_select_screen::open(g, 1, false, false, false, false, false);
                self.base.tick_duration();
            }
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                // :44-52, a for-each over selectedCards (its body changes the queue and the piles)
                let mut i = 0;
                while i < g.ui.hand_select.selected.len() {
                    let c = g.ui.hand_select.selected[i];
                    i += 1;
                    gain_cost(g, c);
                    card_group::move_to_exhaust_pile(g, Pile::Hand, c);
                }
                g.ui.hand_select.were_cards_retrieved = true;
                g.ui.hand_select.selected.clear();
            }
            self.base.tick_duration();
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.p)]
    }
}
