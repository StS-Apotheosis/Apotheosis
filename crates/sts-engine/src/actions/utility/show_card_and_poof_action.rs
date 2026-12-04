//! Java: com/megacrit/cardcrawl/actions/utility/ShowCardAndPoofAction.java   [CALLS(first)]
//!
//! Queued by `UseCardAction` for a `purgeOnUse` card (Double Tap's copies,
//! J:actions/utility/UseCardAction.java:99-104): the card gets an `ExhaustCardEffect` (DEFERRED,
//! `resetAttributes` at its R-FX release; it holds the card until then) and
//! leaves limbo, and `cardInUse` is cleared. No pile receives the card.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::vfx::{self, Effect};

/// `PURGE_DURATION` = 0.2F (:10).
const PURGE_DURATION: f32 = 0.2;

#[derive(Clone, Debug, PartialEq)]
pub struct ShowCardAndPoofAction {
    pub base: ActionBase,
    pub card: CardRef,
}

impl ShowCardAndPoofAction {
    /// `new ShowCardAndPoofAction(card)` (:12-17).
    pub fn new(card: CardRef) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), None, 1);
        base.duration = PURGE_DURATION;
        base.action_type = Some(ActionType::Special);
        ShowCardAndPoofAction { base, card }
    }
}

impl ActionClass for ShowCardAndPoofAction {
    const CLASS: &'static str = "actions.utility.ShowCardAndPoofAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-31).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == PURGE_DURATION {
            vfx::add_to_effect_list(g, Effect::ExhaustCard { c: self.card });
            if g.player.limbo.contains(&self.card) {
                card_group::remove_card(&mut g.player.limbo, self.card);
            }
            g.player.card_in_use = None;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card)]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card);
    }
}
