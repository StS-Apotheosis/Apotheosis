//! Java: com/megacrit/cardcrawl/actions/common/PutOnDeckAction.java   [CALLS(suspend)]
//!
//! Put `amount` hand cards on top of the draw pile (Warcry, Thinking Ahead): picked on the hand
//! select when the hand has more, otherwise every card at random on `cardRandomRng`. The static
//! `numPlaced` it writes has no reader.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::rng;
use crate::screens::hand_card_select_screen;
use crate::site;

#[derive(Clone, Debug, PartialEq)]
pub struct PutOnDeckAction {
    pub base: ActionBase,
    /// `p`: the target cast to `AbstractPlayer`.
    pub p: Creature,
    pub is_random: bool,
}

impl PutOnDeckAction {
    /// `new PutOnDeckAction(target, source, amount, isRandom)` (:18-24): `setValues` makes the
    /// duration 0.5.
    pub fn new(target: Creature, source: Option<Creature>, amount: i32, is_random: bool) -> Self {
        // `this.target = target`, then setValues sets it again.
        let mut base = ActionBase {
            target: Some(target),
            ..ActionBase::default()
        };
        base.set_values(Some(target), source, amount);
        base.action_type = Some(ActionType::CardManipulation);
        PutOnDeckAction {
            base,
            p: target,
            is_random,
        }
    }
}

/// `hand.getRandomCard(cardRandomRng)` (J:cards/CardGroup.java:553-555).
fn random_hand_card(g: &mut Game) -> crate::cards::CardRef {
    let n = g.player.hand.len() as i32;
    let i = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("CardGroup#getRandomCard")
    );
    g.player.hand[i as usize]
}

impl ActionClass for PutOnDeckAction {
    const CLASS: &'static str = "actions.common.PutOnDeckAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("isRandom", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-61).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == 0.5 {
            if (g.player.hand.len() as i32) < self.base.amount {
                self.base.amount = g.player.hand.len() as i32;
            }
            if self.is_random {
                for _ in 0..self.base.amount {
                    let c = random_hand_card(g);
                    card_group::move_to_deck(g, Pile::Hand, c, false);
                }
            } else {
                if g.player.hand.len() as i32 > self.base.amount {
                    // numPlaced = amount: never read
                    hand_card_select_screen::open(
                        g,
                        self.base.amount,
                        false,
                        false,
                        false,
                        false,
                        false,
                    );
                    self.base.tick_duration();
                    return;
                }
                // :45-47, `i < hand.size()` re-read as the hand shrinks
                let mut i = 0;
                while i < g.player.hand.len() {
                    let c = random_hand_card(g);
                    card_group::move_to_deck(g, Pile::Hand, c, self.is_random);
                    i += 1;
                }
            }
        }
        if !g.ui.hand_select.were_cards_retrieved {
            // :51-58, a for-each over selectedCards (its body changes the piles only)
            let mut i = 0;
            while i < g.ui.hand_select.selected.len() {
                let c = g.ui.hand_select.selected[i];
                i += 1;
                card_group::move_to_deck(g, Pile::Hand, c, false);
            }
            card_group::refresh_hand_layout(g);
            g.ui.hand_select.were_cards_retrieved = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p)), Value::Bool(self.is_random)]
    }
}
