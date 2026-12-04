//! Java: com/megacrit/cardcrawl/actions/unique/ApplyBulletTimeAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `ApplyBulletTimeAction` (a leaf action: `Action::ApplyBulletTime`).
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyBulletTimeAction {
    pub base: ActionBase,
}

impl ApplyBulletTimeAction {
    /// `new ApplyBulletTimeAction()` (:9-11).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            ..ActionBase::default()
        };
        ApplyBulletTimeAction { base }
    }
}

impl LeafActionClass for ApplyBulletTimeAction {
    const PORTED: bool = true;
}

impl ActionClass for ApplyBulletTimeAction {
    const CLASS: &'static str = "actions.unique.ApplyBulletTimeAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 36 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-20).
    /// Every card in the hand costs 0 this turn (`setCostForTurn(-9)`, which clamps to 0 for
    /// a card whose `costForTurn` is not negative).
    fn update(&mut self, g: &mut Game) {
        for &c in &g.player.hand {
            abstract_card::set_cost_for_turn(&mut g.cards[c], -9);
        }
        self.base.is_done = true;
    }
}
