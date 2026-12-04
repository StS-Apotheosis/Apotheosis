//! Java: com/megacrit/cardcrawl/actions/unique/RestoreRetainedCardsAction.java   [CALLS(single)]
//!
//! Its `group` is always `AbstractDungeon.player.limbo` (the only caller,
//! DiscardAtEndOfTurnAction), held by reference: the dump shows limbo's current contents.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::creature::Creature;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct RestoreRetainedCardsAction {
    pub base: ActionBase,
}

impl RestoreRetainedCardsAction {
    /// `new RestoreRetainedCardsAction(group)` (:12-15): `setValues(player, this.source, -1)`,
    /// `source` still null there.
    pub fn new() -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), None, -1);
        RestoreRetainedCardsAction { base }
    }
}

impl Default for RestoreRetainedCardsAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for RestoreRetainedCardsAction {
    const CLASS: &'static str = "actions.unique.RestoreRetainedCardsAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("group", FieldType::Cards)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-33).
    fn update(&mut self, g: &mut Game) {
        self.base.is_done = true;
        let mut i = 0;
        while i < g.player.limbo.len() {
            let e = g.player.limbo[i];
            if g.cards[e].retain || g.cards[e].self_retain {
                abstract_card::on_retained(g, e);
                g.player.hand.push(e);
                g.cards[e].retain = false;
                g.player.limbo.remove(i);
            } else {
                i += 1;
            }
        }
        card_group::refresh_hand_layout(g);
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.cards(&cx.g.player.limbo)]
    }

    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in &g.player.limbo {
            v(c);
        }
    }
}
