//! Java: com/megacrit/cardcrawl/actions/common/ObtainPotionAction.java   [CALLS(first)]
//!
//! In combat only Entropic Brew queues it (J:potions/EntropicBrew.java:37-39), one per potion
//! slot, each with the potion `returnRandomPotion(true)` rolled when the brew was drunk.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::potions::Potion;

#[derive(Clone, Debug, PartialEq)]
pub struct ObtainPotionAction {
    pub base: ActionBase,
    /// `potion` (:11). Not declared: `AbstractPotion` has no canonical type, and the field is
    /// on the oracle gate's reasoned allowlist (`UNDECLARED_ALLOWED` in `xtask/src/oracle_gate.rs`):
    /// Entropic Brew queues these on an idle queue at a COMBAT_TURN decision and they finish in
    /// that step, so no decision sees one queued, and the potion each one obtains is in the next
    /// state's `player.potions`.
    pub potion: Potion,
}

impl ObtainPotionAction {
    /// `new ObtainPotionAction(potion)` (:15-19): `actionType = SPECIAL`,
    /// `duration = ACTION_DUR_XFAST` (`startDuration` stays 0).
    pub fn new(potion: Potion) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Special),
            duration: ACTION_DUR_XFAST,
            ..ActionBase::default()
        };
        ObtainPotionAction { base, potion }
    }
}

impl ActionClass for ObtainPotionAction {
    const CLASS: &'static str = "actions.common.ObtainPotionAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-32): on the first call, nothing under Sozu (its `flash()` is display),
    /// else `player.obtainPotion(potion)` (its result unused); then `tickDuration()`.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_XFAST {
            // hasRelic("Sozu"): getRelic("Sozu").flash(), display.
            if !abstract_player::has_relic(g, RelicId::Sozu) {
                abstract_player::obtain_potion(g, self.potion.clone());
            }
        }
        self.base.tick_duration();
    }
}
