//! Java: com/megacrit/cardcrawl/actions/common/ReduceCostAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::helpers::get_all_in_battle_instances;

/// `ReduceCostAction` (a leaf action: `Action::ReduceCost`).
#[derive(Clone, Debug, PartialEq)]
pub struct ReduceCostAction {
    pub base: ActionBase,
    /// `UUID uuid` (:10).
    pub uuid: u32,
    /// `AbstractCard card` (:11).
    pub card: Option<CardRef>,
}

impl ReduceCostAction {
    /// `new ReduceCostAction(card)` (:13-15).
    ///
    /// The `uuid` field stays null in Java; here `u32::MAX`, which no card carries and the dump
    /// maps to the null marker (`DumpCx::uuid`).
    pub fn new(card: CardRef) -> Self {
        ReduceCostAction {
            base: ActionBase::default(),
            uuid: u32::MAX,
            card: Some(card),
        }
    }

    /// `new ReduceCostAction(targetUUID, amount)` (:17-21).
    pub fn new_2(target_uuid: u32, amount: i32) -> Self {
        ReduceCostAction {
            base: ActionBase {
                amount,                     // :19
                duration: ACTION_DUR_XFAST, // :20
                ..ActionBase::default()
            },
            uuid: target_uuid,
            card: None, // :11
        }
    }
}

impl LeafActionClass for ReduceCostAction {
    /// Everything it calls (GetAllInBattleInstances, modifyCostForCombat) is core.
    const PORTED: bool = true;
}

impl ActionClass for ReduceCostAction {
    const CLASS: &'static str = "actions.common.ReduceCostAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 109 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("uuid", FieldType::Uuid),
        FieldDecl::new("card", FieldType::Card),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-34).
    fn update(&mut self, g: &mut Game) {
        match self.card {
            None => {
                let mut cards = std::mem::take(&mut g.scratch.cards);
                get_all_in_battle_instances::get(g, self.uuid, &mut cards);
                for &c in &cards {
                    abstract_card::modify_cost_for_combat(&mut g.cards[c], -1); // :27
                }
                cards.clear();
                g.scratch.cards = cards;
            }
            Some(c) => abstract_card::modify_cost_for_combat(&mut g.cards[c], -1), // :30
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.uuid(self.uuid), cx.card_opt(self.card)]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}
