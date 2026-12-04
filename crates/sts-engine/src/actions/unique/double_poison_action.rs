//! Java: com/megacrit/cardcrawl/actions/unique/DoublePoisonAction.java   [CALLS(single)]

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::poison_power;

/// `DoublePoisonAction` (a leaf action: `Action::DoublePoison`).
#[derive(Clone, Debug, PartialEq)]
pub struct DoublePoisonAction {
    pub base: ActionBase,
}

impl DoublePoisonAction {
    /// `new DoublePoisonAction(target, source)` (:9-14): DEBUFF; `attackEffect` is cosmetic, the
    /// durations stay 0.
    pub fn new(target: Option<Creature>, source: Option<Creature>) -> Self {
        let base = ActionBase {
            target,
            source,
            action_type: Some(ActionType::Debuff),
            ..ActionBase::default()
        };
        DoublePoisonAction { base }
    }
}

impl LeafActionClass for DoublePoisonAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for DoublePoisonAction {
    const CLASS: &'static str = "actions.unique.DoublePoisonAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 44 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-30).
    fn update(&mut self, g: &mut Game) {
        // :18, `this.target != null && this.target.hasPower("Poison")`
        let target = self.base.target;
        let poison =
            target.and_then(|t| get_power(g, t, PowerId::Poison).map(|p| (t, g.powers[p].amount)));
        if let Some((target, poison)) = poison {
            // :19-26, `new ApplyPowerAction(target, source, new PoisonPower(target, source,
            // amount), amount)`
            let amount = poison;
            let source = self.base.source.expect("the card passes the player");
            let pw = poison_power::new(target, source, amount);
            let a = ApplyPowerAction::new(g, Some(target), Some(source), pw, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
        // :29
        self.base.is_done = true;
    }
}
