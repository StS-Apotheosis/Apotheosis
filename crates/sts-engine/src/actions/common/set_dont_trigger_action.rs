//! Java: com/megacrit/cardcrawl/actions/common/SetDontTriggerAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct SetDontTriggerAction {
    pub base: ActionBase,
    pub card: CardRef,
    pub trigger: bool,
}

impl SetDontTriggerAction {
    /// `new SetDontTriggerAction(card, dontTrigger)` (:10-13): no base field is set.
    pub fn new(card: CardRef, dont_trigger: bool) -> Self {
        SetDontTriggerAction {
            base: ActionBase::default(),
            card,
            trigger: dont_trigger,
        }
    }
}

impl ActionClass for SetDontTriggerAction {
    const CLASS: &'static str = "actions.common.SetDontTriggerAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("trigger", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-19).
    fn update(&mut self, g: &mut Game) {
        g.cards[self.card].dont_trigger_on_use = self.trigger;
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card), Value::Bool(self.trigger)]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card);
    }
}
