//! Java: com/megacrit/cardcrawl/actions/unique/BladeFuryAction.java   [CALLS(single)]

use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::{self, CardAt};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;

/// `BladeFuryAction` (a leaf action: `Action::BladeFury`).
#[derive(Clone, Debug, PartialEq)]
pub struct BladeFuryAction {
    pub base: ActionBase,
    /// `boolean upgrade` (:11).
    pub upgrade: bool,
}

impl BladeFuryAction {
    /// `new BladeFuryAction(upgraded)` (:13-15).
    pub fn new(upgraded: bool) -> Self {
        // :14; no `setValues`, `actionType` stays null, the durations 0.
        BladeFuryAction {
            base: ActionBase::default(),
            upgrade: upgraded,
        }
    }
}

impl LeafActionClass for BladeFuryAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for BladeFuryAction {
    const CLASS: &'static str = "actions.unique.BladeFuryAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 50 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("upgrade", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-30).
    fn update(&mut self, g: &mut Game) {
        // :19
        let the_size = g.player.hand.len() as i32;
        if self.upgrade {
            // :21, `new Shiv().makeCopy()`: two constructions, each reads Accuracy.
            let mut shiv = abstract_card::new_card(g, CardId::Shiv);
            let mut s = abstract_card::make_copy_in(g, CardAt::Value(&mut shiv));
            // :22
            abstract_card::upgrade_in(g, CardAt::Value(&mut s));
            let s = g.cards.push(s);
            // :23
            let a = MakeTempCardInHandAction::new(g, s, the_size);
            add_to_top(g, Action::MakeTempCardInHand(a));
        } else {
            // :25
            let shiv = abstract_card::new_card(g, CardId::Shiv);
            let shiv = g.cards.push(shiv);
            let a = MakeTempCardInHandAction::new(g, shiv, the_size);
            add_to_top(g, Action::MakeTempCardInHand(a));
        }
        // :28, above the Shivs: the hand is discarded first.
        let a = DiscardAction::new(
            Creature::Player,
            Some(Creature::Player),
            the_size,
            false,
            false,
        );
        add_to_top(g, Action::Discard(a));
        // :29
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.upgrade)]
    }
}
