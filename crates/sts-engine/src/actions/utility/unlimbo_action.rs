//! Java: com/megacrit/cardcrawl/actions/utility/UnlimboAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, card_group};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::vfx::{self, Effect};

#[derive(Clone, Debug, PartialEq)]
pub struct UnlimboAction {
    pub base: ActionBase,
    pub card: CardRef,
    pub exhaust: bool,
}

impl UnlimboAction {
    /// `new UnlimboAction(card, exhaust)` (:13-17); `new UnlimboAction(card)` passes `false`
    /// (:19-21).
    pub fn new(card: CardRef, exhaust: bool) -> Self {
        UnlimboAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                ..ActionBase::default()
            },
            card,
            exhaust,
        }
    }
}

impl ActionClass for UnlimboAction {
    const CLASS: &'static str = "actions.utility.UnlimboAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("exhaust", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-36). The empty `if (!this.exhaust) {}` is dropped.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_XFAST {
            card_group::remove_card(&mut g.player.limbo, self.card);
            if self.exhaust {
                vfx::add_to_effect_list(g, Effect::ExhaustCard { c: self.card });
            }
            self.base.is_done = true;
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card), Value::Bool(self.exhaust)]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card);
    }
}
