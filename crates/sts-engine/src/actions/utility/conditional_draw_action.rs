//! Java: com/megacrit/cardcrawl/actions/utility/ConditionalDrawAction.java   [CALLS(single)]
//!
//! Impatience: draw `amount` cards (a DrawCardAction on top) only when the hand holds no card of
//! `restrictedType` (an Attack) when this action runs.

use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct ConditionalDrawAction {
    pub base: ActionBase,
    pub restricted_type: CardType,
}

impl ConditionalDrawAction {
    /// `new ConditionalDrawAction(newAmount, restrictedType)` (:12-19): `ACTION_DUR_FAST`, WAIT,
    /// source and target the player, `amount` set directly (no `setValues`).
    pub fn new(new_amount: i32, restricted_type: CardType) -> Self {
        ConditionalDrawAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                action_type: Some(ActionType::Wait),
                source: Some(Creature::Player),
                target: Some(Creature::Player),
                amount: new_amount,
                ..ActionBase::default()
            },
            restricted_type,
        }
    }
}

/// `checkCondition()` (:32-40): no hand card of `ty`.
fn check_condition(g: &Game, ty: CardType) -> bool {
    !g.player.hand.iter().any(|&c| g.cards[c].card_type() == ty)
}

impl ActionClass for ConditionalDrawAction {
    const CLASS: &'static str = "actions.utility.ConditionalDrawAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("restrictedType", FieldType::Enum)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-30): done on the first call; `DrawCardAction(source, amount)` on top when
    /// the condition holds.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if check_condition(g, self.restricted_type) {
                let a = DrawCardAction::new(g, self.base.source, self.base.amount, false);
                add_to_top(g, Action::DrawCard(a));
            }
            self.base.is_done = true;
        }
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::str(self.restricted_type.java_name())]
    }
}
