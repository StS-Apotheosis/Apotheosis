//! Java: com/megacrit/cardcrawl/actions/unique/EnlightenmentAction.java   [CALLS(first)]
//!
//! Enlightenment: every hand card costing more than 1 this turn costs 1 this turn; upgraded, its
//! cost for the rest of the combat too.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct EnlightenmentAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
    pub for_combat: bool,
}

impl EnlightenmentAction {
    /// `new EnlightenmentAction(forRestOfCombat)` (:13-18): CARD_MANIPULATION,
    /// `ACTION_DUR_FAST`.
    pub fn new(for_rest_of_combat: bool) -> Self {
        EnlightenmentAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            p: Creature::Player,
            for_combat: for_rest_of_combat,
        }
    }
}

impl ActionClass for EnlightenmentAction {
    const CLASS: &'static str = "actions.unique.EnlightenmentAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("forCombat", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-37): on the first call, over the hand from index 0: `costForTurn > 1`
    /// becomes 1 (`isCostModifiedForTurn`), and with `forCombat` `cost > 1` becomes 1
    /// (`isCostModified`); then `tickDuration`.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            for i in 0..g.player.hand.len() {
                let c = &mut g.cards[g.player.hand[i]];
                if c.cost_for_turn > 1 {
                    c.cost_for_turn = 1;
                    c.is_cost_modified_for_turn = true;
                }
                if self.for_combat && c.cost > 1 {
                    c.cost = 1;
                    c.is_cost_modified = true;
                }
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p)), Value::Bool(self.for_combat)]
    }
}
