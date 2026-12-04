//! Java: com/megacrit/cardcrawl/actions/watcher/FollowUpAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;
use crate::generated::enums::CardType;

/// `FollowUpAction` (a leaf action: `Action::FollowUp`).
#[derive(Clone, Debug, PartialEq)]
pub struct FollowUpAction {
    pub base: ActionBase,
}

impl FollowUpAction {
    /// The implicit constructor: the field initialisers only.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        FollowUpAction {
            base: ActionBase::default(),
        }
    }
}

impl LeafActionClass for FollowUpAction {
    /// Everything it creates (GainEnergyAction, the VFX placeholder) is ported.
    const PORTED: bool = true;
}

impl ActionClass for FollowUpAction {
    const CLASS: &'static str = "actions.watcher.FollowUpAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 52 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-27).
    fn update(&mut self, g: &mut Game) {
        // :15-17 the card played before this action's own card
        let played = &g.am.cards_played_this_combat;
        if played.len() >= 2 && g.cards[played[played.len() - 2]].card_type() == CardType::Attack {
            add_to_top(g, Action::GainEnergy(GainEnergyAction::new(1)));
            // :19-23 VFXAction(MiracleEffect, 0.0F or 0.3F by FAST_MODE)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        self.base.is_done = true;
    }
}
