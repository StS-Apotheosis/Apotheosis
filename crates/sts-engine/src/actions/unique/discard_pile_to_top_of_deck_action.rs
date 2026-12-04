//! Java: com/megacrit/cardcrawl/actions/unique/DiscardPileToTopOfDeckAction.java   [CALLS(suspend)]
//!
//! Put a discard-pile card on top of the draw pile (Headbutt): the only card at once, a pick on
//! the grid otherwise. The grid opens on the discard pile itself and cannot be cancelled; its
//! pick closes it, and this action reads the selection in the next pass (DESIGN §4.10).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FASTER;
use crate::rooms::abstract_room;
use crate::screens::grid_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct DiscardPileToTopOfDeckAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player` (a field initialiser).
    pub p: Creature,
}

impl DiscardPileToTopOfDeckAction {
    /// `new DiscardPileToTopOfDeckAction(source)` (:17-21): `setValues(null, source, this.amount)`
    /// with `amount` still 0, then `duration = ACTION_DUR_FASTER`.
    pub fn new(source: Option<Creature>) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, source, 0);
        base.action_type = Some(ActionType::CardManipulation);
        base.duration = ACTION_DUR_FASTER;
        DiscardPileToTopOfDeckAction {
            base,
            p: Creature::Player,
        }
    }
}

impl ActionClass for DiscardPileToTopOfDeckAction {
    const CLASS: &'static str = "actions.unique.DiscardPileToTopOfDeckAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-59).
    fn update(&mut self, g: &mut Game) {
        if abstract_room::is_battle_ending(g) {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == ACTION_DUR_FASTER {
            if g.player.discard.is_empty() {
                self.base.is_done = true;
                return;
            }
            if g.player.discard.len() == 1 {
                // :34-38: discardPile.removeCard(tmp), then discardPile.moveToDeck(tmp, false)
                let tmp = *g.player.discard.last().expect("one card");
                card_group::remove_card(&mut g.player.discard, tmp);
                card_group::move_to_deck(g, Pile::Discard, tmp, false);
            }
            if g.player.discard.len() as i32 > self.base.amount {
                // open(discardPile, 1, TEXT[0], false, false, false, false): no cancel
                grid_select_screen::open(g, Pile::Discard, 1, false, false, false, false);
                self.base.tick_duration();
                return;
            }
        }
        if !g.ui.grid.selected.is_empty() {
            // :47-55, a for-each over selectedCards (its body changes the piles only)
            let mut i = 0;
            while i < g.ui.grid.selected.len() {
                let c = g.ui.grid.selected[i];
                i += 1;
                card_group::remove_card(&mut g.player.discard, c);
                card_group::move_to_deck(g, Pile::Hand, c, false);
            }
            g.ui.grid.selected.clear();
            card_group::refresh_hand_layout(g);
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p))]
    }
}
