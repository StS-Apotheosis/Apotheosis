//! Java: com/megacrit/cardcrawl/actions/defect/ShuffleAllAction.java   [CALLS(multi)]

use crate::actions::common::put_on_deck_action::PutOnDeckAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{card_group, soul_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::relics;

/// `ShuffleAllAction` (a leaf action: `Action::ShuffleAll`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShuffleAllAction {
    pub base: ActionBase,
    /// `boolean shuffled` (:20).
    pub shuffled: bool,
    /// `boolean vfxDone` (:21).
    pub vfx_done: bool,
    /// `int count` (:22).
    pub count: i32,
}

impl ShuffleAllAction {
    /// `new ShuffleAllAction()` (:24-35).
    /// `setValues(null, null, 0)`, SHUFFLE; SHUFFLE_TIP is pinned seen (O7: no FtueTip); then
    /// every relic's `onShuffle` (an enhanced-for, :32-34), as EmptyDeckShuffleAction's.
    pub fn new(g: &mut Game) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, None, 0);
        base.action_type = Some(ActionType::Shuffle);
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_shuffle(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        ShuffleAllAction {
            base,
            shuffled: false,
            vfx_done: false,
            count: 0,
        }
    }
}

impl LeafActionClass for ShuffleAllAction {
    /// Everything it creates (PutOnDeckAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ShuffleAllAction {
    const CLASS: &'static str = "actions.defect.ShuffleAllAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 48 instances.
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("shuffled", FieldType::Bool),
        FieldDecl::new("vfxDone", FieldType::Bool),
        FieldDecl::new("count", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:38-65).
    /// The first call queues the hand's cards onto the draw pile at the top of the queue (they
    /// go after this action finishes: it stays the current action) and shuffles the discard pile
    /// on `shuffleRng`; each call then sends the discard pile's first card to the draw pile through
    /// the soul (`souls.shuffle`: a push on top in the shuffled pile's hidden order, `crate::know`).
    fn update(&mut self, g: &mut Game) {
        if !self.shuffled {
            self.shuffled = true;
            // :42 `new PutOnDeckAction(p, p, 99, true)`
            let a = PutOnDeckAction::new(Creature::Player, Some(Creature::Player), 99, true);
            add_to_top(g, Action::PutOnDeck(a));
            // :43 `discardPile.shuffle(shuffleRng)` (J:cards/CardGroup.java:623-625)
            let mut pile = std::mem::take(&mut g.player.discard);
            card_group::shuffle(g, &mut pile);
            g.player.discard = pile;
        }
        if !self.vfx_done {
            // :47-59 the iterator's first card, removed from the discard pile
            if !g.player.discard.is_empty() {
                self.count += 1;
                let e = g.player.discard.remove(0);
                soul_group::shuffle(g, e, self.count >= 11);
                return;
            }
            self.vfx_done = true;
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.shuffled),
            Value::Bool(self.vfx_done),
            Value::Int(self.count as i64),
        ]
    }
}
