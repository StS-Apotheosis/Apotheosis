//! Java: com/megacrit/cardcrawl/actions/defect/ScrapeFollowUpAction.java   [CALLS(single)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::game::Game;

/// `ScrapeFollowUpAction` (a leaf action: `Action::ScrapeFollowUp`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrapeFollowUpAction {
    pub base: ActionBase,
}

impl ScrapeFollowUpAction {
    /// `new ScrapeFollowUpAction()` (:11-13).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let base = ActionBase {
            duration: 0.001,
            ..ActionBase::default()
        };
        ScrapeFollowUpAction { base }
    }
}

impl LeafActionClass for ScrapeFollowUpAction {
    /// Everything it creates (WaitAction, a cosmetic slot) is ported; it reads the draw history.
    const PORTED: bool = true;
}

impl ActionClass for ScrapeFollowUpAction {
    const CLASS: &'static str = "actions.defect.ScrapeFollowUpAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 51 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-28).
    fn update(&mut self, g: &mut Game) {
        // WaitAction(0.4F)
        add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        self.base.tick_duration();
        if self.base.is_done {
            // :20-26, over `DrawCardAction.drawnCards` (`g.am.drawn_cards`; the loop's calls
            // change no draw history).
            let mut i = 0;
            while i < g.am.drawn_cards.len() {
                let c = g.am.drawn_cards[i];
                i += 1;
                if g.cards[c].cost_for_turn != 0 && !g.cards[c].free_to_play_once {
                    card_group::move_to_discard_pile(g, Pile::Hand, c);
                    abstract_card::trigger_on_manual_discard(g, c);
                    game_action_manager::increment_discard(g, false);
                }
            }
        }
    }
}
