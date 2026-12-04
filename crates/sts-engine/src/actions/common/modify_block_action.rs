//! Java: com/megacrit/cardcrawl/actions/common/ModifyBlockAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::game::Game;
use crate::helpers::get_all_in_battle_instances;

/// `ModifyBlockAction` (a leaf action: `Action::ModifyBlock`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModifyBlockAction {
    pub base: ActionBase,
    /// `UUID uuid` (:9).
    pub uuid: u32,
}

impl ModifyBlockAction {
    /// `new ModifyBlockAction(targetUUID, amount)` (:11-15).
    ///
    /// `setValues(this.target, this.source, amount)` reads the still-null base fields, so target
    /// and source stay null.
    pub fn new(target_uuid: u32, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, None, amount);
        base.action_type = Some(ActionType::CardManipulation);
        ModifyBlockAction {
            base,
            uuid: target_uuid,
        }
    }
}

impl LeafActionClass for ModifyBlockAction {
    /// Everything it calls (GetAllInBattleInstances) is core.
    const PORTED: bool = true;
}

impl ActionClass for ModifyBlockAction {
    const CLASS: &'static str = "actions.common.ModifyBlockAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 78 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("uuid", FieldType::Uuid)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-27).
    ///
    /// `baseBlock + amount` is a Java int sum (wraps). The `baseDamage < 0` clamp is the Java's
    /// own (it reads `baseDamage`, not `baseBlock`, :21-23).
    fn update(&mut self, g: &mut Game) {
        // The set, in the reusable scratch list (no allocation).
        let mut cards = std::mem::take(&mut g.scratch.cards);
        get_all_in_battle_instances::get(g, self.uuid, &mut cards);
        for &c in &cards {
            let card = &mut g.cards[c];
            card.base_block = card.base_block.wrapping_add(self.base.amount);
            if card.base_damage < 0 {
                card.base_damage = 0;
            }
        }
        cards.clear();
        g.scratch.cards = cards;
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.uuid(self.uuid)]
    }
}
