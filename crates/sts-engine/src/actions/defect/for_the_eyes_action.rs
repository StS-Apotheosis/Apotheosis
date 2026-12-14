//! Java: com/megacrit/cardcrawl/actions/defect/ForTheEyesAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::powers::weak_power;

/// `ForTheEyesAction` (a leaf action: `Action::ForTheEyes`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForTheEyesAction {
    pub base: ActionBase,
    /// `AbstractMonster m` (:10).
    pub m: Option<Creature>,
}

impl ForTheEyesAction {
    /// `new ForTheEyesAction(weakAmt, m)` (:12-16).
    pub fn new(weak_amt: i32, m: Option<Creature>) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Wait),
            amount: weak_amt,
            ..ActionBase::default()
        };
        ForTheEyesAction { base, m }
    }
}

impl LeafActionClass for ForTheEyesAction {
    /// Everything it creates (ApplyPowerAction, WeakPower) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ForTheEyesAction {
    const CLASS: &'static str = "actions.defect.ForTheEyesAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 79 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("m", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-25).
    /// Weak when the monster's intent has a damage number (`getIntentBaseDmg() >= 0`,
    /// J:monsters/AbstractMonster.java:1335-1337), whatever its state now.
    fn update(&mut self, g: &mut Game) {
        // Not Java (`crate::world`): the intent read below, when a world may have sampled it.
        // Its result shows on a monster that can take a power (the Weak, or the Artifact it
        // costs, or neither; `ApplyPowerAction` does nothing to a dead or escaping target), so
        // under Runic Dome the player learns there whether the move has a damage number
        // (`crate::move_dist::learned`).
        if let Some(m) = self.m.and_then(|m| m.monster()) {
            crate::world::mark_move_read(g, m);
            let mo = g.mons.get(m);
            if !mo.is_dead_or_escaped() {
                let attacks = mo.intent_base_dmg >= 0;
                crate::move_dist::learned(g, m, attacks, |mv| mv.base_damage >= 0);
            }
        }
        // :20
        if let Some(m) = self.m
            && g.mons
                .get(
                    m.monster()
                        .expect("ForTheEyesAction.m is an AbstractMonster"),
                )
                .intent_base_dmg
                >= 0
        {
            // :21
            let amount = self.base.amount;
            let w = weak_power::new(m, amount, false);
            let a = ApplyPowerAction::new(g, Some(m), Some(Creature::Player), w, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.m)]
    }
}
