//! Java: com/megacrit/cardcrawl/actions/unique/DualWieldAction.java   [CALLS(suspend)]
//!
//! Copy an attack or power in hand (Dual Wield): at once when one card qualifies, otherwise
//! picked on the hand select with the others set aside. Each copy is a
//! `MakeTempCardInHandAction` of the card's `makeStatEquivalentCopy()`, on top of the queue.

use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, HeldCards, abstract_card, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::hand_card_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct DualWieldAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
    pub dupe_amount: i32,
    /// `cannotDuplicate`: the hand cards set aside while the screen is up.
    pub cannot_duplicate: HeldCards,
}

impl DualWieldAction {
    /// `new DualWieldAction(source, amount)` (:22-28): `setValues(player, source, amount)`, then
    /// `duration = 0.25F`.
    pub fn new(source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), source, amount);
        base.action_type = Some(ActionType::Draw);
        base.duration = 0.25;
        DualWieldAction {
            base,
            p: Creature::Player,
            dupe_amount: amount,
            cannot_duplicate: HeldCards::new(),
        }
    }

    /// `returnCards()` (:92-98).
    fn return_cards(&self, g: &mut Game) {
        for &c in &self.cannot_duplicate {
            g.player.hand.push(c);
        }
        card_group::refresh_hand_layout(g);
    }
}

/// `isDualWieldable(card)` (:100-102): an attack or a power.
fn is_dual_wieldable(g: &Game, c: CardRef) -> bool {
    matches!(g.cards[c].card_type(), CardType::Attack | CardType::Power)
}

/// `addToTop(new MakeTempCardInHandAction(c.makeStatEquivalentCopy()))` (:48, :66, :76, :79):
/// the copy is made now, and the action's one card (amount 1) is a further copy of it.
fn make_temp_in_hand(g: &mut Game, c: CardRef) {
    let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(c));
    let copy = g.cards.push(copy);
    let a = MakeTempCardInHandAction::new(g, copy, 1);
    add_to_top(g, Action::MakeTempCardInHand(a));
}

impl ActionClass for DualWieldAction {
    const CLASS: &'static str = "actions.unique.DualWieldAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("dupeAmount", FieldType::Int),
        FieldDecl::new("cannotDuplicate", FieldType::Cards),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:30-90).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            for i in 0..g.player.hand.len() {
                let c = g.player.hand[i];
                if !is_dual_wieldable(g, c) {
                    self.cannot_duplicate.push(c);
                }
            }
            if self.cannot_duplicate.len() == g.player.hand.len() {
                self.base.is_done = true;
                return;
            }
            if g.player.hand.len() - self.cannot_duplicate.len() == 1 {
                // :45-54
                let mut i = 0;
                while i < g.player.hand.len() {
                    let c = g.player.hand[i];
                    if is_dual_wieldable(g, c) {
                        for _ in 0..self.dupe_amount {
                            make_temp_in_hand(g, c);
                        }
                        self.base.is_done = true;
                        return;
                    }
                    i += 1;
                }
            }
            // :57 hand.group.removeAll(cannotDuplicate): identity
            let cannot = &self.cannot_duplicate;
            g.player.hand.retain(|c| !cannot.contains(c));
            if g.player.hand.len() > 1 {
                hand_card_select_screen::open(g, 1, false, false, false, false, false);
                self.base.tick_duration();
                return;
            }
            if g.player.hand.len() == 1 {
                // :64-71 (unreachable: one duplicable card returned above)
                let top = *g.player.hand.last().expect("one card");
                for _ in 0..self.dupe_amount {
                    make_temp_in_hand(g, top);
                }
                self.return_cards(g);
                self.base.is_done = true;
            }
        }
        if !g.ui.hand_select.were_cards_retrieved {
            // :74-87, a for-each over selectedCards
            let mut i = 0;
            while i < g.ui.hand_select.selected.len() {
                let c = g.ui.hand_select.selected[i];
                i += 1;
                make_temp_in_hand(g, c);
                for _ in 0..self.dupe_amount {
                    make_temp_in_hand(g, c);
                }
            }
            self.return_cards(g);
            g.ui.hand_select.were_cards_retrieved = true;
            g.ui.hand_select.selected.clear();
            self.base.is_done = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            Value::Int(self.dupe_amount as i64),
            cx.cards(&self.cannot_duplicate),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in &self.cannot_duplicate {
            v(c);
        }
    }
}
