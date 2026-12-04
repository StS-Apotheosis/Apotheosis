//! Java: com/megacrit/cardcrawl/actions/common/GainGoldAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;

/// `GainGoldAction` (a leaf action: `Action::GainGold`).
#[derive(Clone, Debug, PartialEq)]
pub struct GainGoldAction {
    pub base: ActionBase,
}

impl GainGoldAction {
    /// `new GainGoldAction(amount)` (:7-9).
    pub fn new(amount: i32) -> Self {
        let base = ActionBase {
            amount,
            ..ActionBase::default()
        };
        GainGoldAction { base }
    }
}

impl LeafActionClass for GainGoldAction {
    /// `player.gainGold(amount)`; creates nothing.
    const PORTED: bool = true;
}

impl ActionClass for GainGoldAction {
    const CLASS: &'static str = "actions.common.GainGoldAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 50 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:12-15).
    fn update(&mut self, g: &mut Game) {
        abstract_player::gain_gold(g, self.base.amount);
        self.base.is_done = true;
    }
}
