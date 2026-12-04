//! Java: com/megacrit/cardcrawl/actions/watcher/TriggerMarksAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;
use crate::powers;

/// `TriggerMarksAction` (a leaf action: `Action::TriggerMarks`).
#[derive(Clone, Debug, PartialEq)]
pub struct TriggerMarksAction {
    pub base: ActionBase,
    /// `AbstractCard card` (:10).
    pub card: Option<CardRef>,
}

impl TriggerMarksAction {
    /// `new TriggerMarksAction(callingCard)` (:12-14).
    pub fn new(calling_card: CardRef) -> Self {
        // No `setValues`, no duration, no `actionType`: the base's defaults.
        TriggerMarksAction {
            base: ActionBase::default(),
            card: Some(calling_card),
        }
    }
}

impl LeafActionClass for TriggerMarksAction {
    /// Everything it calls (the powers' `triggerMarks`) is core.
    const PORTED: bool = true;
}

impl ActionClass for TriggerMarksAction {
    const CLASS: &'static str = "actions.watcher.TriggerMarksAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 66 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-25).
    fn update(&mut self, g: &mut Game) {
        let card = self
            .card
            .expect("TriggerMarksAction holds its calling card");
        // :18-22, a for-each over the room's monsters (dead ones included) and a for-each over
        // each one's powers.
        let mut mi = 0;
        while mi < g.mons.list.len() {
            let cme_len = g.mons.list.len();
            let mut pi = 0;
            while pi < g.mons.list[mi].c.powers.len() {
                let cme_len = g.mons.list[mi].c.powers.len();
                let p = g.mons.list[mi].c.powers[pi];
                powers::trigger_marks(g, p, card);
                pi += 1;
                crate::cme_guard!(cme_len, g.mons.list[mi].c.powers.len(), pi);
            }
            mi += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card_opt(self.card)]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}
