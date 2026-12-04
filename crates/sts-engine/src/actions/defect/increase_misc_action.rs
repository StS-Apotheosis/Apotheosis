//! Java: com/megacrit/cardcrawl/actions/defect/IncreaseMiscAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::helpers::get_all_in_battle_instances;

/// `IncreaseMiscAction` (a leaf action: `Action::IncreaseMisc`).
#[derive(Clone, Debug, PartialEq)]
pub struct IncreaseMiscAction {
    pub base: ActionBase,
    /// `int miscIncrease` (:10).
    pub misc_increase: i32,
    /// `UUID uuid` (:11).
    pub uuid: u32,
}

impl IncreaseMiscAction {
    /// `new IncreaseMiscAction(targetUUID, miscValue, miscIncrease)` (:13-16).
    pub fn new(target_uuid: u32, _misc_value: i32, misc_increase: i32) -> Self {
        // `miscValue` is not kept (:13-16); `setValues` is not called: the base's defaults.
        IncreaseMiscAction {
            base: ActionBase::default(),
            misc_increase,
            uuid: target_uuid,
        }
    }
}

impl LeafActionClass for IncreaseMiscAction {
    /// Changes no pile; creates nothing.
    const PORTED: bool = true;
}

impl ActionClass for IncreaseMiscAction {
    const CLASS: &'static str = "actions.defect.IncreaseMiscAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 30 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("miscIncrease", FieldType::Int),
        FieldDecl::new("uuid", FieldType::Uuid),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-36).
    fn update(&mut self, g: &mut Game) {
        let inc = self.misc_increase;
        // :21-27, an enhanced-for over the master deck (its body changes no list). Java int
        // arithmetic (`iadd`).
        for i in 0..g.player.master_deck.len() {
            if g.player.master_deck[i].uuid == self.uuid {
                let c = &mut g.player.master_deck[i];
                c.misc = c.misc.wrapping_add(inc);
                abstract_card::apply_powers_master_deck(g, i);
                let c = &mut g.player.master_deck[i];
                c.base_block = c.misc;
                c.is_block_modified = false;
            }
        }
        // :29-33, over the set (the reusable scratch list: no allocation).
        let mut cards = std::mem::take(&mut g.scratch.cards);
        get_all_in_battle_instances::get(g, self.uuid, &mut cards);
        for &c in &cards {
            g.cards[c].misc = g.cards[c].misc.wrapping_add(inc);
            abstract_card::apply_powers(g, c);
            g.cards[c].base_block = g.cards[c].misc;
        }
        cards.clear();
        g.scratch.cards = cards;
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.misc_increase as i64), cx.uuid(self.uuid)]
    }
}
