//! Java: com/megacrit/cardcrawl/actions/watcher/ChooseOneAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::card_reward_screen;

/// `ChooseOneAction` (a leaf action: `Action::ChooseOne`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChooseOneAction {
    pub base: ActionBase,
    /// `ArrayList<AbstractCard> choices` (:10).
    pub choices: Vec<CardRef>,
}

impl ChooseOneAction {
    /// `new ChooseOneAction(choices)` (:12-15).
    pub fn new(choices: Vec<CardRef>) -> Self {
        let base = ActionBase {
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        ChooseOneAction { base, choices }
    }
}

impl LeafActionClass for ChooseOneAction {
    /// Opens the choose-one screen (`card_reward_screen::choose_one_open`); the pick runs the option card's `onChoseThisOption`.
    const PORTED: bool = true;
}

impl ActionClass for ChooseOneAction {
    const CLASS: &'static str = "actions.watcher.ChooseOneAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 166 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("choices", FieldType::Cards)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-25).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            card_reward_screen::choose_one_open(g, &self.choices);
            self.base.tick_duration();
        } else {
            self.base.tick_duration();
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.cards(&self.choices)]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in &self.choices {
            v(c);
        }
    }
}
