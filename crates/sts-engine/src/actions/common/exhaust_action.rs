//! Java: com/megacrit/cardcrawl/actions/common/ExhaustAction.java   [CALLS(suspend)]
//!
//! Exhaust `amount` hand cards: all of them when the hand is not larger (a path that returns
//! without ticking and re-enters its first-call guard with an empty hand on the next call, DESIGN
//! §4.6), at random on `cardRandomRng`, or picked on the hand select (Burning Pact, True Grit+,
//! Elixir, Purity). The static `numExhausted` it writes has no reader.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::rng;
use crate::screens::hand_card_select_screen;
use crate::site;

#[derive(Clone, Debug, PartialEq)]
pub struct ExhaustAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
    pub is_random: bool,
    pub any_number: bool,
    pub can_pick_zero: bool,
}

impl ExhaustAction {
    /// `new ExhaustAction(amount, isRandom, anyNumber, canPickZero)` (:21-29). The other
    /// constructors are this one: `(amount, canPickZero)` (:53-55), `(amount, isRandom,
    /// anyNumber)` (:57-59), `(isRandom, anyNumber, canPickZero)` with `amount = 99` (:49-51); the
    /// target/source overloads (:31-47) also set `target` and `source` ([`Self::with_target`]).
    /// `setValues` is never called.
    pub fn new(amount: i32, is_random: bool, any_number: bool, can_pick_zero: bool) -> Self {
        let base = ActionBase {
            amount,
            duration: ACTION_DUR_FAST,
            start_duration: ACTION_DUR_FAST,
            action_type: Some(ActionType::Exhaust),
            ..ActionBase::default()
        };
        ExhaustAction {
            base,
            p: Creature::Player,
            is_random,
            any_number,
            can_pick_zero,
        }
    }

    /// `new ExhaustAction(amount, isRandom, anyNumber, canPickZero, duration)` (:61-64): the
    /// four-argument constructor, then `duration = startDuration = duration` (Fiend Fire's
    /// FAST_MODE form passes `ACTION_DUR_XFAST`).
    pub fn with_duration(
        amount: i32,
        is_random: bool,
        any_number: bool,
        can_pick_zero: bool,
        duration: f32,
    ) -> Self {
        let mut a = Self::new(amount, is_random, any_number, can_pick_zero);
        a.base.duration = duration;
        a.base.start_duration = duration;
        a
    }

    /// The target/source overloads (:31-47): the four-argument constructor, then
    /// `this.target = target; this.source = source`.
    pub fn with_target(mut self, target: Option<Creature>, source: Option<Creature>) -> Self {
        self.base.target = target;
        self.base.source = source;
        self
    }
}

impl ActionClass for ExhaustAction {
    const CLASS: &'static str = "actions.common.ExhaustAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("isRandom", FieldType::Bool),
        FieldDecl::new("anyNumber", FieldType::Bool),
        FieldDecl::new("canPickZero", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:66-112).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
                return;
            }
            if !self.any_number && g.player.hand.len() as i32 <= self.base.amount {
                // :74-86: every card, top first; no tick (the next call finds an empty hand).
                self.base.amount = g.player.hand.len() as i32;
                // numExhausted = amount: never read
                let tmp = g.player.hand.len();
                for _ in 0..tmp {
                    let c = *g.player.hand.last().expect("tmp cards remain");
                    card_group::move_to_exhaust_pile(g, Pile::Hand, c);
                }
                // checkForPactAchievement(): an achievement
                return;
            }
            if !self.is_random {
                // :88-93
                hand_card_select_screen::open(
                    g,
                    self.base.amount,
                    self.any_number,
                    self.can_pick_zero,
                    false,
                    false,
                    false,
                );
                self.base.tick_duration();
                return;
            }
            // :95-99
            for _ in 0..self.base.amount {
                // hand.getRandomCard(cardRandomRng) (J:cards/CardGroup.java:553-555)
                let n = g.player.hand.len() as i32;
                let i = rng!(
                    g,
                    CardRandomRng.random(n - 1),
                    site!("CardGroup#getRandomCard")
                );
                let c = g.player.hand[i as usize];
                g.tally.random_exhausts += 1; // not Java: game::Tally
                card_group::move_to_exhaust_pile(g, Pile::Hand, c);
            }
        }
        if !g.ui.hand_select.were_cards_retrieved {
            // :102-109, a for-each over selectedCards (its body changes the piles only)
            let mut i = 0;
            while i < g.ui.hand_select.selected.len() {
                let c = g.ui.hand_select.selected[i];
                i += 1;
                card_group::move_to_exhaust_pile(g, Pile::Hand, c);
            }
            g.ui.hand_select.were_cards_retrieved = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            Value::Bool(self.is_random),
            Value::Bool(self.any_number),
            Value::Bool(self.can_pick_zero),
        ]
    }
}
