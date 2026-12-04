//! Java: com/megacrit/cardcrawl/actions/unique/GamblingChipAction.java   [CALLS(suspend)]
//!
//! Discard any number of hand cards and draw that many (Gambling Chip, Gambler's Brew): an
//! any-number, can-pick-zero hand select. Its first call opens the screen whatever the hand holds
//! (an empty hand too); the call after the screen closes reads the selection.

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_bottom, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::screens::hand_card_select_screen;

use crate::actions::common::draw_card_action::DrawCardAction;

#[derive(Clone, Debug, PartialEq)]
pub struct GamblingChipAction {
    pub base: ActionBase,
    /// `p`: declared, never assigned (null); the draw it queues has no source.
    pub p: Option<Creature>,
    pub notchip: bool,
}

impl GamblingChipAction {
    /// `new GamblingChipAction(source)` (:20-24) and `(source, notChip)` (:26-30):
    /// `setValues(player, source, -1)` (duration 0.5).
    pub fn new(source: Option<Creature>, not_chip: bool) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), source, -1);
        base.action_type = Some(ActionType::CardManipulation);
        GamblingChipAction {
            base,
            p: None,
            notchip: not_chip,
        }
    }
}

impl ActionClass for GamblingChipAction {
    const CLASS: &'static str = "actions.unique.GamblingChipAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("notchip", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:32-60).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == 0.5 {
            // TEXT[1] or TEXT[0]: the message only
            hand_card_select_screen::open(g, 99, true, true, false, false, false);
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            self.base.tick_duration();
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                if !g.ui.hand_select.selected.is_empty() {
                    let n = g.ui.hand_select.selected.len() as i32;
                    let a = DrawCardAction::new(g, self.p, n, false);
                    add_to_top(g, Action::DrawCard(a));
                    // A for-each over selectedCards (its body changes the piles only).
                    let mut i = 0;
                    while i < g.ui.hand_select.selected.len() {
                        let c = g.ui.hand_select.selected[i];
                        i += 1;
                        card_group::move_to_discard_pile(g, Pile::Hand, c);
                        game_action_manager::increment_discard(g, false);
                        abstract_card::trigger_on_manual_discard(g, c);
                    }
                }
                g.ui.hand_select.were_cards_retrieved = true;
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.p), Value::Bool(self.notchip)]
    }
}
