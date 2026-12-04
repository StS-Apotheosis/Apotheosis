//! Java: com/megacrit/cardcrawl/actions/common/EmptyDeckShuffleAction.java   [CALLS(multi)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{card_group, soul_group};
use crate::cov;
use crate::coverage::Cov;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::relics;

#[derive(Clone, Debug, PartialEq)]
pub struct EmptyDeckShuffleAction {
    pub base: ActionBase,
    pub shuffled: bool,
    pub vfx_done: bool,
    pub count: i32,
}

impl EmptyDeckShuffleAction {
    /// `new EmptyDeckShuffleAction()` (:22-33): the relics' `onShuffle` hooks run here.
    pub fn new(g: &mut Game) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, None, 0);
        base.action_type = Some(ActionType::Shuffle);
        // SHUFFLE_TIP is pinned seen (O7): no FtueTip.
        let mut i = 0;
        while i < g.player.relics.len() {
            relics::on_shuffle(g, i);
            i += 1;
        }
        EmptyDeckShuffleAction {
            base,
            shuffled: false,
            vfx_done: false,
            count: 0,
        }
    }
}

impl ActionClass for EmptyDeckShuffleAction {
    const CLASS: &'static str = "actions.common.EmptyDeckShuffleAction";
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

    /// `update()` (:35-61): shuffle once, then one card per call to the draw pile.
    fn update(&mut self, g: &mut Game) {
        if !self.shuffled {
            self.shuffled = true;
            g.tally.shuffles_refill += 1; // not Java: game::Tally
            let mut pile = std::mem::take(&mut g.player.discard);
            card_group::shuffle(g, &mut pile);
            g.player.discard = pile;
        }
        if !self.vfx_done {
            if !g.player.discard.is_empty() {
                self.count += 1;
                let e = g.player.discard.remove(0);
                if g.cards[e].card_type() == CardType::Status {
                    cov!(g, Cov::ReshuffleWithStatus);
                }
                soul_group::shuffle(g, e, self.count >= 11);
                return;
            }
            self.vfx_done = true;
        }
        self.base.is_done = true;
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.shuffled),
            Value::Bool(self.vfx_done),
            Value::Int(self.count as i64),
        ]
    }
}
