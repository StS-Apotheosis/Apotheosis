//! Java: com/megacrit/cardcrawl/actions/watcher/HeadStompAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::powers::weak_power;

/// `HeadStompAction` (a leaf action: `Action::HeadStomp`).
#[derive(Clone, Debug, PartialEq)]
pub struct HeadStompAction {
    pub base: ActionBase,
    /// `AbstractMonster m` (:11).
    pub m: Option<Creature>,
    /// `int magicNumber` (:12).
    pub magic_number: i32,
}

impl HeadStompAction {
    /// `new HeadStompAction(monster, vulnAmount)` (:14-17).
    pub fn new(monster: Option<Creature>, vuln_amount: i32) -> Self {
        HeadStompAction {
            base: ActionBase::default(),
            m: monster,
            magic_number: vuln_amount,
        }
    }
}

impl LeafActionClass for HeadStompAction {
    /// Everything it creates (ApplyPowerAction, WeakPower) is ported.
    const PORTED: bool = true;
}

impl ActionClass for HeadStompAction {
    const CLASS: &'static str = "actions.watcher.HeadStompAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 56 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("magicNumber", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-28).
    fn update(&mut self, g: &mut Game) {
        // :21-23 the card played before this action's own card (the last entry is the card
        // that queued it)
        let played = &g.am.cards_played_this_combat;
        if played.len() >= 2 && g.cards[played[played.len() - 2]].card_type() == CardType::Attack {
            let magic = self.magic_number;
            let owner = self.m.expect("HeadStompAction applies to its monster");
            let w = weak_power::new(owner, magic, false);
            let a = ApplyPowerAction::new(g, self.m, Some(Creature::Player), w, magic);
            add_to_top(g, Action::ApplyPower(a));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.m), Value::Int(self.magic_number as i64)]
    }
}
