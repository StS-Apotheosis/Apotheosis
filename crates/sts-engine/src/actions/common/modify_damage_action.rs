//! Java: com/megacrit/cardcrawl/actions/common/ModifyDamageAction.java   [CALLS(single)]
//!
//! Its one field, `UUID uuid`, is declared with the `uuid` canonical type (canonical_state.md
//! §13, M3 track X: the card table's uuid class); until that type it was allowlisted as
//! undeclared.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::game::Game;
use crate::helpers::get_all_in_battle_instances;

#[derive(Clone, Debug, PartialEq)]
pub struct ModifyDamageAction {
    pub base: ActionBase,
    /// `UUID uuid`: the Rust card uuid (`Card::uuid`).
    pub uuid: u32,
}

impl ModifyDamageAction {
    /// `new ModifyDamageAction(targetUUID, amount)` (:11-15): `setValues(this.target,
    /// this.source, amount)` reads the still-null base fields, so target and source stay null.
    pub fn new(target_uuid: u32, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, None, amount);
        base.action_type = Some(ActionType::CardManipulation);
        ModifyDamageAction {
            base,
            uuid: target_uuid,
        }
    }
}

impl ActionClass for ModifyDamageAction {
    const CLASS: &'static str = "actions.common.ModifyDamageAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("uuid", FieldType::Uuid)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-27). `baseDamage + amount` is a Java int sum (wraps).
    fn update(&mut self, g: &mut Game) {
        // The set, in the reusable scratch list (no allocation).
        let mut cards = std::mem::take(&mut g.scratch.cards);
        get_all_in_battle_instances::get(g, self.uuid, &mut cards);
        for &c in &cards {
            let card = &mut g.cards[c];
            card.base_damage = card.base_damage.wrapping_add(self.base.amount);
            if card.base_damage < 0 {
                card.base_damage = 0;
            }
        }
        cards.clear();
        g.scratch.cards = cards;
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.uuid(self.uuid)]
    }
}
