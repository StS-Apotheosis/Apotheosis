//! Java: com/megacrit/cardcrawl/actions/defect/BarrageAction.java   [CALLS(single)]

use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;

/// `BarrageAction` (a leaf action: `Action::Barrage`).
#[derive(Clone, Debug, PartialEq)]
pub struct BarrageAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:11).
    pub info: DamageInfo,
    /// `AbstractCreature target` (:12).
    pub target: Option<Creature>,
}

impl BarrageAction {
    /// `new BarrageAction(m, info)` (:14-17).
    pub fn new(m: Option<Creature>, info: DamageInfo) -> Self {
        BarrageAction {
            base: ActionBase::default(),
            info,
            target: m,
        }
    }
}

impl LeafActionClass for BarrageAction {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;
}

impl ActionClass for BarrageAction {
    const CLASS: &'static str = "actions.defect.BarrageAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 59 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("target", FieldType::Creature),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-28).
    fn update(&mut self, g: &mut Game) {
        // `i < orbs.size()` is read each pass; nothing here changes the list.
        for i in 0..g.player.orbs.len() {
            if !g.player.orbs.as_slice()[i].is_empty_slot() {
                // One `info` object is shared by every DamageAction in Java. Its only write is
                // the target's Intangible clamp (`output = 1` when `output > 0`), which is
                // idempotent, and no reader sees the object between the actions.
                // The target is `AbstractCreature target` (a monster here): `this.target`.
                let a = DamageAction::new(g, self.target, DamageInfoRef::Owned(self.info));
                add_to_top(g, Action::Damage(a));
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info), cx.creature(self.target)]
    }
}
