//! Java: com/megacrit/cardcrawl/actions/utility/HandCheckAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group;
use crate::creature::Creature;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct HandCheckAction {
    pub base: ActionBase,
}

impl HandCheckAction {
    /// `new HandCheckAction()` (:6-8): `player = AbstractDungeon.player`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for HandCheckAction {
    const CLASS: &'static str = "actions.utility.HandCheckAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("player", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:10-14): `hand.applyPowers()`; `glowCheck` is display.
    fn update(&mut self, g: &mut Game) {
        card_group::apply_powers_hand(g);
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(Creature::Player))]
    }
}
