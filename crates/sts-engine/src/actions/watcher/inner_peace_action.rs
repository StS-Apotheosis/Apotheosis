//! Java: com/megacrit/cardcrawl/actions/watcher/InnerPeaceAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;
use crate::generated::ids::StanceId;

/// `InnerPeaceAction` (a leaf action: `Action::InnerPeace`).
#[derive(Clone, Debug, PartialEq)]
pub struct InnerPeaceAction {
    pub base: ActionBase,
}

impl InnerPeaceAction {
    /// `new InnerPeaceAction(amount)` (:8-10).
    pub fn new(amount: i32) -> Self {
        let base = ActionBase {
            amount,
            ..ActionBase::default()
        };
        InnerPeaceAction { base }
    }
}

impl LeafActionClass for InnerPeaceAction {
    /// Everything it creates (DrawCardAction, ChangeStanceAction, CalmStance) is ported.
    const PORTED: bool = true;
}

impl ActionClass for InnerPeaceAction {
    const CLASS: &'static str = "actions.watcher.InnerPeaceAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 51 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:13-21).
    /// In Calm, draw; else Calm. Both at the top.
    fn update(&mut self, g: &mut Game) {
        if g.player.stance.id() == StanceId::Calm {
            // :15 `new DrawCardAction(amount)` is `this(null, amount, false)` (DrawCardAction:45-47)
            let a = DrawCardAction::new(g, None, self.base.amount, false);
            add_to_top(g, Action::DrawCard(a));
        } else {
            // :17
            add_to_top(
                g,
                Action::ChangeStance(ChangeStanceAction::new(StanceId::Calm)),
            );
        }
        self.base.is_done = true;
    }
}
