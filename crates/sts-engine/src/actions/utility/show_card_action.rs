//! Java: com/megacrit/cardcrawl/actions/utility/ShowCardAction.java   [CALLS(first)]
//!
//! Queued by `UseCardAction` for a played power card (J:actions/utility/UseCardAction.java:107,
//! just before `hand.empower` at :114); it runs after the empower: it takes the card out of limbo
//! (an autoplayed card) and clears `cardInUse`. The action holds the card until it is done.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, card_group};
use crate::creature::Creature;
use crate::game::Game;

/// `PURGE_DURATION` = 0.2F (:9).
const PURGE_DURATION: f32 = 0.2;

#[derive(Clone, Debug, PartialEq)]
pub struct ShowCardAction {
    pub base: ActionBase,
    pub card: CardRef,
}

impl ShowCardAction {
    /// `new ShowCardAction(card)` (:11-16).
    pub fn new(card: CardRef) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), None, 1);
        base.duration = PURGE_DURATION;
        base.action_type = Some(ActionType::Special);
        ShowCardAction { base, card }
    }
}

impl ActionClass for ShowCardAction {
    const CLASS: &'static str = "actions.utility.ShowCardAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-29).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == PURGE_DURATION {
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
