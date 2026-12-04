//! Java: com/megacrit/cardcrawl/actions/defect/FTLAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;

/// `FTLAction` (a leaf action: `Action::FTL`).
#[derive(Clone, Debug, PartialEq)]
pub struct FTLAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:11).
    pub info: DamageInfo,
    /// `AbstractCreature target` (:12).
    pub target: Option<Creature>,
    /// `int cardPlayCount` (:13).
    pub card_play_count: i32,
}

impl FTLAction {
    /// `new FTLAction(target, info, cardPlayCount)` (:15-19).
    /// The class's own `target` field hides the base's, which stays null; no `setValues`, so
    /// the base keeps its initial values (duration 0, `actionType` null).
    pub fn new(target: Option<Creature>, info: DamageInfo, card_play_count: i32) -> Self {
        FTLAction {
            base: ActionBase::default(),
            info,
            target,
            card_play_count,
        }
    }
}

impl LeafActionClass for FTLAction {
    /// Everything it creates (DamageAction, DrawCardAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for FTLAction {
    const CLASS: &'static str = "actions.defect.FTLAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 60 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("target", FieldType::Creature),
        FieldDecl::new("cardPlayCount", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:22-29).
    /// The hit goes to the bottom; with fewer than `cardPlayCount` other cards played this turn,
    /// a draw of 1 goes to the top (so it runs before the hit).
    fn update(&mut self, g: &mut Game) {
        // :23, attackEffect SLASH_HORIZONTAL: cosmetic
        let a = DamageAction::new(g, self.target, DamageInfoRef::Owned(self.info));
        add_to_bottom(g, Action::Damage(a));
        // :24
        if g.am.cards_played_this_turn.len() as i32 - 1 < self.card_play_count {
            // :25
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_top(g, Action::DrawCard(a));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.damage_info(&self.info),
            cx.creature(self.target),
            Value::Int(self.card_play_count as i64),
        ]
    }
}
