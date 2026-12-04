//! Java: com/megacrit/cardcrawl/actions/unique/ExpertiseAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;

/// `ExpertiseAction` (a leaf action: `Action::Expertise`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpertiseAction {
    pub base: ActionBase,
}

impl ExpertiseAction {
    /// `new ExpertiseAction(source, amount)` (:9-12).
    pub fn new(source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        // :10: `setValues(this.target, source, amount)` reads the still-null target.
        base.set_values(None, source, amount);
        // :11
        base.action_type = Some(ActionType::Wait);
        ExpertiseAction { base }
    }
}

impl LeafActionClass for ExpertiseAction {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ExpertiseAction {
    const CLASS: &'static str = "actions.unique.ExpertiseAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 43 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-22).
    fn update(&mut self, g: &mut Game) {
        // :16
        let to_draw = self.base.amount - g.player.hand.len() as i32;
        if to_draw > 0 {
            // :18
            let a = DrawCardAction::new(g, self.base.source, to_draw, false);
            add_to_top(g, Action::DrawCard(a));
        }
        // :21
        self.base.is_done = true;
    }
}
