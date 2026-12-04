//! Java: com/megacrit/cardcrawl/actions/common/DiscardAction.java   [CALLS(suspend)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::monsters::monster_group;
use crate::rng;
use crate::screens::hand_card_select_screen;
use crate::site;

#[derive(Clone, Debug, PartialEq)]
pub struct DiscardAction {
    pub base: ActionBase,
    /// `p`: the target cast to `AbstractPlayer`.
    pub p: Creature,
    pub is_random: bool,
    pub end_turn: bool,
}

impl DiscardAction {
    /// `new DiscardAction(target, source, amount, isRandom, endTurn)` (:26-33).
    pub fn new(
        target: Creature,
        source: Option<Creature>,
        amount: i32,
        is_random: bool,
        end_turn: bool,
    ) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(target), source, amount);
        base.action_type = Some(ActionType::Discard);
        base.duration = ACTION_DUR_XFAST;
        DiscardAction {
            base,
            p: target,
            is_random,
            end_turn,
        }
    }
}

impl ActionClass for DiscardAction {
    const CLASS: &'static str = "actions.common.DiscardAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("isRandom", FieldType::Bool),
        FieldDecl::new("endTurn", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:35-99).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_XFAST {
            if monster_group::are_monsters_basically_dead(g) {
                self.base.is_done = true;
                return;
            }
            if g.player.hand.len() as i32 <= self.base.amount {
                self.base.amount = g.player.hand.len() as i32;
                let tmp = g.player.hand.len();
                for _ in 0..tmp {
                    let c = *g.player.hand.last().expect("tmp cards remain");
                    card_group::move_to_discard_pile(g, Pile::Hand, c);
                    if !self.end_turn {
                        abstract_card::trigger_on_manual_discard(g, c);
                    }
                    game_action_manager::increment_discard(g, self.end_turn);
                }
                card_group::apply_powers_hand(g);
                self.base.tick_duration();
                return;
            }
            if !self.is_random {
                // :62-78, the hand select (numDiscarded = amount: never read).
                if self.base.amount < 0 {
                    hand_card_select_screen::open(g, 99, true, true, false, false, false);
                    card_group::apply_powers_hand(g);
                    self.base.tick_duration();
                    return;
                }
                if g.player.hand.len() as i32 > self.base.amount {
                    hand_card_select_screen::open(
                        g,
                        self.base.amount,
                        false,
                        false,
                        false,
                        false,
                        false,
                    );
                }
                card_group::apply_powers_hand(g);
                self.base.tick_duration();
                return;
            }
            for _ in 0..self.base.amount {
                // hand.getRandomCard(cardRandomRng) (J:cards/CardGroup.java:553-555)
                let n = g.player.hand.len() as i32;
                let i = rng!(
                    g,
                    CardRandomRng.random(n - 1),
                    site!("CardGroup#getRandomCard")
                );
                let c = g.player.hand[i as usize];
                g.tally.random_discards += 1; // not Java: game::Tally
                card_group::move_to_discard_pile(g, Pile::Hand, c);
                abstract_card::trigger_on_manual_discard(g, c);
                game_action_manager::increment_discard(g, self.end_turn);
            }
        }
        if !g.ui.hand_select.were_cards_retrieved {
            // A for-each over selectedCards: the body moves cards out of the hand only.
            let mut i = 0;
            while i < g.ui.hand_select.selected.len() {
                let c = g.ui.hand_select.selected[i];
                i += 1;
                card_group::move_to_discard_pile(g, Pile::Hand, c);
                abstract_card::trigger_on_manual_discard(g, c);
                game_action_manager::increment_discard(g, self.end_turn);
            }
            g.ui.hand_select.were_cards_retrieved = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            Value::Bool(self.is_random),
            Value::Bool(self.end_turn),
        ]
    }
}
