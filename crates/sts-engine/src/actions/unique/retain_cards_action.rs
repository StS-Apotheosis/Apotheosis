//! Java: com/megacrit/cardcrawl/actions/unique/RetainCardsAction.java   [CALLS(suspend)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::screens::hand_card_select_screen;

/// `RetainCardsAction` (a leaf action: `Action::RetainCards`).
#[derive(Clone, Debug, PartialEq)]
pub struct RetainCardsAction {
    pub base: ActionBase,
}

impl RetainCardsAction {
    /// `new RetainCardsAction(source, amount)` (:15-18).
    pub fn new(source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), source, amount);
        base.action_type = Some(ActionType::CardManipulation);
        RetainCardsAction { base }
    }
}

impl LeafActionClass for RetainCardsAction {
    /// Everything it creates (WaitAction, a cosmetic slot) is ported.
    const PORTED: bool = true;
}

impl ActionClass for RetainCardsAction {
    const CLASS: &'static str = "actions.unique.RetainCardsAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 84 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-41).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == 0.5 {
            // :23 open(TEXT[0], amount, anyNumber false, canPickZero true, forTransform false,
            // forUpgrade false, upTo true): any number up to `amount`, zero allowed.
            hand_card_select_screen::open(g, self.base.amount, false, true, false, false, true);
            // WaitAction(0.25F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            self.base.tick_duration();
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                // :28-35, a for-each over selectedCards (not cleared here, as in Java)
                let mut i = 0;
                while i < g.ui.hand_select.selected.len() {
                    let c = g.ui.hand_select.selected[i];
                    i += 1;
                    if !g.cards[c].is_ethereal {
                        g.cards[c].retain = true;
                    }
                    g.player.hand.push(c);
                }
                g.ui.hand_select.were_cards_retrieved = true;
            }
            self.base.tick_duration();
        }
    }
}
