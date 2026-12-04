//! Java: com/megacrit/cardcrawl/actions/common/DrawCardAction.java   [CALLS(multi)]

use crate::actions::common::empty_deck_shuffle_action::EmptyDeckShuffleAction;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, TICK};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group;
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::vfx::{self, player_turn_effect};

#[derive(Clone, Debug, PartialEq)]
pub struct DrawCardAction {
    pub base: ActionBase,
    pub shuffle_check: bool,
    pub clear_draw_history: bool,
    pub follow_up_action: Option<Box<Action>>,
}

impl DrawCardAction {
    /// `new DrawCardAction(source, amount, endTurnDraw)` (:22-34). With `endTurnDraw` the
    /// constructor builds a `PlayerTurnEffect`, a CTOR effect whose logic runs here and which is
    /// never stored (DESIGN §4.7).
    pub fn new(g: &mut Game, source: Option<Creature>, amount: i32, end_turn_draw: bool) -> Self {
        if end_turn_draw {
            player_turn_effect::ctor(g);
        }
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), source, amount);
        base.action_type = Some(ActionType::Draw);
        // FAST_MODE
        base.duration = ACTION_DUR_XFAST;
        DrawCardAction {
            base,
            shuffle_check: false,
            clear_draw_history: true,
            follow_up_action: None,
        }
    }

    /// `new DrawCardAction(amount, clearDrawHistory)` (:40-43) → `this(null, amount, false)`.
    pub fn with_history(g: &mut Game, amount: i32, clear_draw_history: bool) -> Self {
        let mut a = Self::new(g, None, amount, false);
        a.clear_draw_history = clear_draw_history;
        a
    }

    /// `new DrawCardAction(amount, action, clearDrawHistory)` (:53-56).
    pub fn with_follow_up(
        g: &mut Game,
        amount: i32,
        follow_up: Option<Box<Action>>,
        clear_draw_history: bool,
    ) -> Self {
        let mut a = Self::with_history(g, amount, clear_draw_history);
        a.follow_up_action = follow_up;
        a
    }

    /// `endActionWithFollowUp()` (:132-137). Java keeps the follow-up in its field while also
    /// queueing it; the queued copy is a clone here (follow-ups are M2 content).
    fn end_action_with_follow_up(&mut self, g: &mut Game) {
        self.base.is_done = true;
        if let Some(f) = &self.follow_up_action {
            add_to_top(g, (**f).clone());
        }
    }
}

impl ActionClass for DrawCardAction {
    const CLASS: &'static str = "actions.common.DrawCardAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("shuffleCheck", FieldType::Bool),
        FieldDecl::new("clearDrawHistory", FieldType::Bool),
        FieldDecl::new("followUpAction", FieldType::Action),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:58-130). The static `drawnCards` is `g.am.drawn_cards` (its readers are the
    /// follow-up actions of Escape Plan's and Scrape's draws; the canonical state does not hold
    /// it, canonical_state.md §10 says why). `SoulGroup.isActive()` is always false under
    /// R-SOUL, and R-FX's end-of-turn draw release stands in for its wait (below).
    fn update(&mut self, g: &mut Game) {
        // R-FX's end-of-turn draw release (DESIGN §4.7; user decision 2026-10-11, the Codex
        // finding of bridge_1791764319): in Java a draw waits while any soul flies (:73), and a
        // `ShowCardAndAddToDrawPileEffect` or `ShowCardAndAddToDiscardEffect` ends in a soul
        // whose landing is `clearPowers` on its card (J:cards/Soul.java:214-226). A draw after
        // the player's turn is over (Dark Embrace on an ethereal card's exhaust, Evolve on a
        // status it draws; Runic Cube, Centennial Puzzle and Gremlin Horn at the end of the turn
        // or in the monster turn) comes, in a long end of turn, late enough for the game to have
        // sent that soul and waited for it: the card is reset in its pile, and the draw's
        // Corruption discount on it stands (`cost` 1, `costForTurn` 0). So the pending DEFERRED
        // effects complete here, before the draw, as they do at the turn start (the game's order
        // is a race; DESIGN §4.7 says which side this takes); a draw within the player's turn
        // (Pommel Strike, Burning Pact, an autoplay chain) follows its effect too closely for the
        // soul to exist and keeps the boundary release. The oracle's `Pump.beforeAmUpdate`
        // releases before this call under the same predicate.
        if game_action_manager::player_turn_over(g) && vfx::deferred_pending(g) {
            crate::cov!(g, crate::coverage::Cov::DeferredReleasedAtEndOfTurnDraw);
            vfx::complete_deferred(g);
        }
        if self.clear_draw_history {
            self.clear_draw_history = false;
            g.am.drawn_cards.clear();
        }
        if has_power(g, Creature::Player, PowerId::NoDraw) {
            // flash
            self.end_action_with_follow_up(g);
        } else if self.base.amount <= 0 {
            self.end_action_with_follow_up(g);
        } else {
            let deck_size = g.player.draw.len() as i32;
            let discard_size = g.player.discard.len() as i32;
            // !SoulGroup.isActive(): always (R-SOUL)
            if deck_size + discard_size == 0 {
                self.end_action_with_follow_up(g);
            } else if g.player.hand.len() == 10 {
                // createHandIsFullDialog: UI
                self.end_action_with_follow_up(g);
            } else {
                if !self.shuffle_check {
                    // Java `int` sums (JLS §15.18.2): `amount` can be a spec-driven
                    // `gameHandSize` up to i32::MAX, and with cards already in hand the sum
                    // wraps negative, so the clamp is skipped exactly as in Java.
                    let hand = g.player.hand.len() as i32;
                    if self.base.amount.wrapping_add(hand) > 10 {
                        let hand_size_and_draw =
                            10i32.wrapping_sub(self.base.amount.wrapping_add(hand));
                        self.base.amount = self.base.amount.wrapping_add(hand_size_and_draw);
                    }
                    if self.base.amount > deck_size {
                        let tmp = self.base.amount - deck_size;
                        let follow = self.follow_up_action.clone();
                        let a = DrawCardAction::with_follow_up(g, tmp, follow, false);
                        add_to_top(g, Action::DrawCard(a));
                        let s = EmptyDeckShuffleAction::new(g);
                        add_to_top(g, Action::EmptyDeckShuffle(s));
                        if deck_size != 0 {
                            let d = DrawCardAction::with_history(g, deck_size, false);
                            add_to_top(g, Action::DrawCard(d));
                        }
                        self.base.amount = 0;
                        self.base.is_done = true;
                        return;
                    }
                    self.shuffle_check = true;
                }
                self.base.duration -= TICK;
                if self.base.amount != 0 && self.base.duration < 0.0 {
                    // FAST_MODE
                    self.base.duration = ACTION_DUR_XFAST;
                    self.base.amount -= 1;
                    if let Some(&top) = g.player.draw.last() {
                        // drawnCards.add(drawPile.getTopCard())
                        g.am.drawn_cards.push(top);
                        abstract_player::draw(g);
                        card_group::refresh_hand_layout(g);
                    } else {
                        // "Player attempted to draw from an empty drawpile" (logged)
                        self.end_action_with_follow_up(g);
                    }
                    if self.base.amount == 0 {
                        self.end_action_with_follow_up(g);
                    }
                }
            }
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.shuffle_check),
            Value::Bool(self.clear_draw_history),
            cx.action_opt(self.follow_up_action.as_deref()),
        ]
    }

    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(f) = &self.follow_up_action {
            f.visit_cards(g, v);
        }
    }
}
