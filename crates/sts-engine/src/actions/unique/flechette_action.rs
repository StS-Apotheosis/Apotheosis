//! Java: com/megacrit/cardcrawl/actions/unique/FlechetteAction.java   [CALLS(single)]

use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `FlechetteAction` (a leaf action: `Action::Flechette`).
#[derive(Clone, Debug, PartialEq)]
pub struct FlechetteAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:14).
    pub info: DamageInfo,
}

impl FlechetteAction {
    /// `new FlechetteAction(target, info)` (:16-21).
    /// BLOCK, the target, no `setValues`.
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Block),
            target,
            ..ActionBase::default()
        };
        FlechetteAction { base, info }
    }
}

impl LeafActionClass for FlechetteAction {
    const PORTED: bool = true;
}

impl ActionClass for FlechetteAction {
    const CLASS: &'static str = "actions.unique.FlechetteAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 50 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-35).
    /// For every skill in the hand, a hit and then its VFXAction at the top (so the VFX runs
    /// first). Java hands the one `info` object to every DamageAction; each gets a copy here
    /// (as in DamagePerAttackPlayedAction: they differ only on a monster with
    /// IntangiblePlayer, which no monster of the game has). `skipWait` is cosmetic (FAST_MODE).
    fn update(&mut self, g: &mut Game) {
        let target = self.base.target;
        let mut i = 0;
        while i < g.player.hand.len() {
            let c = g.player.hand[i];
            if g.cards[c].card_type() == CardType::Skill {
                let a = DamageAction::new(g, target, DamageInfoRef::Owned(self.info));
                add_to_top(g, Action::Damage(a));
                // `target.hb` is never null for a creature: VFXAction(ThrowDaggerEffect)
                if target.is_some() {
                    add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                }
            }
            i += 1;
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
