//! Java: com/megacrit/cardcrawl/actions/utility/ScryAction.java   [CALLS(suspend)]
//!
//! Scry: the top `amount` cards of the draw pile shown on a grid; the player picks any number
//! of them (none included) and they go to the discard pile. A core action: three cards, a power
//! and a relic queue it. Golden Eye is read by its id, in the constructor: at queue time.
//!
//! **`triggerOnScry` runs on every call** (:64-66 stand outside the first-call block, before
//! `tickDuration()`): every card of the discard pile gets it once per `update()`. The action
//! lasts `ACTION_DUR_FAST` and is not called while its grid is up, so at `TICK` that is three
//! calls: one before the grid (the discard pile as it was), two after the confirm (with the
//! cards just discarded). Weave is the one overrider (J:cards/purple/Weave.java:38-40: a
//! `DiscardToHandAction` at the bottom per call), so a Weave that lay in the discard pile gets
//! three such actions and one the scry discarded gets two; the first to run moves the card and
//! the others find it gone. The unmodified game calls once per frame of the 0.25 s (15 at 60
//! frames a second), which changes only the number of those no-op actions (docs/DEVIATIONS.md
//! §5). Ported literally, as `DiscoveryAction` is.
//!
//! **The draw pile's public knowledge** (not Java: `crate::know`). The grid shows the top
//! cards in pile order, the top card first (`tmpGroup.addToTop` of `group.get(size - i - 1)`,
//! :46-48), so when it opens each shown card's position is public
//! ([`DrawKnow::reveal_top`](crate::know::DrawKnow::reveal_top)). The discards leave through
//! the hooked `moveToDiscardPile`, so the kept cards stay known, in their order, on top.
//! Nothing is learned when the action ends without a grid (the monsters dead, an empty pile).
//!
//! **The opener** (not Java: [`ScryOpener`]). The env's observation names who opened a select
//! screen (`sts_env`'s select block, schema 2.0). A card's scry is the card in use; the two hooks
//! that queue a scry outside a card's `use` (Foresight's power at the turn's start, Melange at a
//! shuffle) have no card of their own, and with no card in use the two cannot be told apart, so
//! each marks its action (the mark goes before a card in use, should one be in use when
//! Melange's grid opens: a shuffle comes from a draw). Bookkeeping only: no game logic reads it, it
//! is no Java field and no part of the canonical state ([`ActionClass::FIELDS`] and `f` below do
//! not name it: `fields_digest` and every dump are as they were), and an Ironclad queues no scry.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::characters::abstract_player::has_relic;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::monster_group;
use crate::powers;
use crate::screens::grid_select_screen;

/// Who queued a [`ScryAction`] (not Java; the module docs): a card's `use` (every constructor
/// call but two), or one of the two hooks that scry with no card of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScryOpener {
    /// A card's `use`: the opener is the card in use.
    #[default]
    Card,
    /// `ForesightPower.atStartOfTurn` (J:powers/watcher/ForesightPower.java:29-37).
    Foresight,
    /// `Melange.onShuffle` (J:relics/Melange.java:20-24).
    Melange,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScryAction {
    pub base: ActionBase,
    /// `startingDuration` (:15).
    pub starting_duration: f32,
    /// Not Java, not canonical state: who queued the action ([`ScryOpener`]).
    pub opener: ScryOpener,
}

impl ScryAction {
    /// `new ScryAction(numCards)` (:17-27): `amount = numCards`, plus 2 when the player holds
    /// Golden Eye now (`hasRelic("GoldenEye")`; the relic's `flash()` is display);
    /// CARD_MANIPULATION; `startingDuration = duration = ACTION_DUR_FAST`. No `setValues`.
    pub fn new(g: &Game, num_cards: i32) -> Self {
        let mut amount = num_cards;
        if has_relic(g, RelicId::GoldenEye) {
            amount = amount.wrapping_add(2);
        }
        ScryAction {
            base: ActionBase {
                amount,
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            starting_duration: ACTION_DUR_FAST,
            opener: ScryOpener::Card,
        }
    }

    /// The action marked as queued by `opener` (the two hooks; the module docs).
    pub fn opened_by(mut self, opener: ScryOpener) -> Self {
        self.opener = opener;
        self
    }
}

impl ActionClass for ScryAction {
    const CLASS: &'static str = "actions.utility.ScryAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("startingDuration", FieldType::Float)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:29-70).
    fn update(&mut self, g: &mut Game) {
        if monster_group::are_monsters_basically_dead(g) {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == self.starting_duration {
            // :35-37, a for-each over `player.powers` (Nirvana gains block), before the
            // empty-pile return.
            let mut i = 0;
            while i < g.player.c.powers.len() {
                let cme_len = g.player.c.powers.len();
                let p = g.player.c.powers[i];
                powers::on_scry(g, p);
                i += 1;
                crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
            }
            if g.player.draw.is_empty() {
                self.base.is_done = true;
                return;
            }
            // :44-53 `tmpGroup` (the reusable scratch list: no allocation). `addToTop` appends
            // and `addToBottom` inserts at index 0 (J:cards/CardGroup.java:504-510), so in both
            // branches the group starts with the draw pile's top card and goes down the pile.
            let mut tmp = std::mem::take(&mut g.scratch.cards);
            tmp.clear();
            let size = g.player.draw.len();
            if self.base.amount != -1 {
                // `i < Math.min(amount, drawPile.size())`: no card for an amount below 1.
                let n = self.base.amount.min(size as i32);
                let mut i = 0;
                while i < n {
                    tmp.push(g.player.draw[size - i as usize - 1]);
                    i += 1;
                }
            } else {
                // No class of the game builds a scry of -1 (Golden Eye would make it 1).
                for i in 0..size {
                    tmp.insert(0, g.player.draw[i]);
                }
            }
            // :55 `gridSelectScreen.open(tmpGroup, amount, true, TEXT[0])`
            grid_select_screen::open_group_any_number(g, &tmp, self.base.amount, true);
            // Not Java (`crate::know`): the grid shows these cards in pile order from the top.
            g.know.draw.reveal_top(&tmp);
            tmp.clear();
            g.scratch.cards = tmp;
        } else if !g.ui.grid.selected.is_empty() {
            // :57-59, a for-each over `selectedCards` (its body changes the piles only).
            let mut i = 0;
            while i < g.ui.grid.selected.len() {
                let c = g.ui.grid.selected[i];
                i += 1;
                card_group::move_to_discard_pile(g, Pile::Draw, c);
            }
            g.ui.grid.selected.clear();
        }
        // :64-66, a for-each over the discard pile, on every call (the module docs).
        let mut i = 0;
        while i < g.player.discard.len() {
            let cme_len = g.player.discard.len();
            let c = g.player.discard[i];
            abstract_card::trigger_on_scry(g, c);
            i += 1;
            crate::cme_guard!(cme_len, g.player.discard.len(), i);
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::f32(self.starting_duration)]
    }
}
