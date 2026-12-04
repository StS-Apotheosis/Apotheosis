//! Java: com/megacrit/cardcrawl/actions/watcher/SanctityAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::game::Game;
use crate::generated::enums::CardType;

/// `SanctityAction` (a leaf action: `Action::Sanctity`).
#[derive(Clone, Debug, PartialEq)]
pub struct SanctityAction {
    pub base: ActionBase,
    /// `int amtToDraw` (:14).
    pub amt_to_draw: i32,
}

impl SanctityAction {
    /// `new SanctityAction(amount)` (:16-18).
    pub fn new(amount: i32) -> Self {
        SanctityAction {
            base: ActionBase::default(),
            amt_to_draw: amount,
        }
    }
}

impl LeafActionClass for SanctityAction {
    /// Everything it creates (DrawCardAction, SFXAction, the VFX placeholders) is ported.
    const PORTED: bool = true;
}

impl ActionClass for SanctityAction {
    const CLASS: &'static str = "actions.watcher.SanctityAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 48 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("amtToDraw", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-32).
    fn update(&mut self, g: &mut Game) {
        // :22-24 the card played before this action's own card
        let played = &g.am.cards_played_this_combat;
        if played.len() >= 2 && g.cards[played[played.len() - 2]].card_type() == CardType::Skill {
            let a = DrawCardAction::new(g, None, self.amt_to_draw, false);
            add_to_top(g, Action::DrawCard(a));
            // :26 VFXAction(SanctityEffect)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            // :27 SFXAction("HEAL_1")
            add_to_top(g, Action::Sfx(SfxAction::new()));
            // :28 VFXAction(BorderFlashEffect, 0.1F)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.amt_to_draw as i64)]
    }
}
