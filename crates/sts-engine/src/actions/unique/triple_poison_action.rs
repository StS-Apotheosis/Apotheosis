//! Java: com/megacrit/cardcrawl/actions/unique/TriplePoisonAction.java   [CALLS(single)]

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::poison_power;

/// `TriplePoisonAction` (a leaf action: `Action::TriplePoison`).
#[derive(Clone, Debug, PartialEq)]
pub struct TriplePoisonAction {
    pub base: ActionBase,
}

impl TriplePoisonAction {
    /// `new TriplePoisonAction(target, source)` (:9-14): DEBUFF; `attackEffect` is cosmetic, the
    /// durations stay 0.
    pub fn new(target: Option<Creature>, source: Option<Creature>) -> Self {
        let base = ActionBase {
            target,
            source,
            action_type: Some(ActionType::Debuff),
            ..ActionBase::default()
        };
        TriplePoisonAction { base }
    }
}

impl LeafActionClass for TriplePoisonAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for TriplePoisonAction {
    const CLASS: &'static str = "actions.unique.TriplePoisonAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 37 instances.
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
        // :18, `this.target.hasPower("Poison")` (a null target is an NPE in Java)
        let target = self
            .base
            .target
            .expect("TriplePoisonAction dereferences its target");
        let poison = get_power(g, target, PowerId::Poison).map(|p| g.powers[p].amount);
        if let Some(poison) = poison {
            // :19-26, `new ApplyPowerAction(target, source, new PoisonPower(target, source,
            // amount * 2), amount * 2)`
            let amount = poison.wrapping_mul(2);
            let source = self.base.source.expect("the card passes the player");
            let pw = poison_power::new(target, source, amount);
            let a = ApplyPowerAction::new(g, Some(target), Some(source), pw, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
        // :29
        self.base.is_done = true;
    }
}
