//! Java: com/megacrit/cardcrawl/actions/unique/EstablishmentPowerAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::game::Game;

/// `EstablishmentPowerAction` (a leaf action: `Action::EstablishmentPower`).
#[derive(Clone, Debug, PartialEq)]
pub struct EstablishmentPowerAction {
    pub base: ActionBase,
    /// `int discountAmount` (:8).
    pub discount_amount: i32,
}

impl EstablishmentPowerAction {
    /// `new EstablishmentPowerAction(discountAmount)` (:10-12).
    pub fn new(discount_amount: i32) -> Self {
        EstablishmentPowerAction {
            base: ActionBase::default(),
            discount_amount,
        }
    }
}

impl LeafActionClass for EstablishmentPowerAction {
    /// Everything it creates is ported (it queues nothing).
    const PORTED: bool = true;
}

impl ActionClass for EstablishmentPowerAction {
    const CLASS: &'static str = "actions.unique.EstablishmentPowerAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 100 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("discountAmount", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-23).
    fn update(&mut self, g: &mut Game) {
        // :16-20 every retained card of the hand costs `discountAmount` less for the combat
        let amt = self.discount_amount;
        let mut i = 0;
        while i < g.player.hand.len() {
            let c = g.player.hand[i];
            if g.cards[c].self_retain || g.cards[c].retain {
                abstract_card::modify_cost_for_combat(&mut g.cards[c], -amt);
            }
            i += 1;
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.discount_amount as i64)]
    }
}
