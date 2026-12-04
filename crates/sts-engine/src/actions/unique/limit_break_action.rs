//! Java: com/megacrit/cardcrawl/actions/unique/LimitBreakAction.java   [CALLS(first)]
//!
//! Java constructs `new StrengthPower(p, strAmt)` in `update()`; the card that queues the action
//! passes that constructor in ([`PowerCtor`]: core code may not name a power class).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::PowerCtor;

#[derive(Clone, Debug, PartialEq)]
pub struct LimitBreakAction {
    pub base: ActionBase,
    /// `AbstractPlayer p`.
    pub p: Creature,
    /// `new StrengthPower(owner, amount)` (not a Java field).
    pub new_strength: PowerCtor,
}

impl LimitBreakAction {
    /// `new LimitBreakAction()` (:13-17); `new_strength` is StrengthPower's constructor.
    pub fn new(new_strength: PowerCtor) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Wait),
            duration: ACTION_DUR_XFAST,
            ..ActionBase::default()
        };
        LimitBreakAction {
            base,
            p: Creature::Player,
            new_strength,
        }
    }
}

impl ActionClass for LimitBreakAction {
    const CLASS: &'static str = "actions.unique.LimitBreakAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-27): stack the current Strength amount again (a negative amount too).
    fn update(&mut self, g: &mut Game) {
        let p = self.p;
        if self.base.duration == ACTION_DUR_XFAST
            && let Some(s) = get_power(g, p, PowerId::Strength)
        {
            let str_amt = g.powers[s].amount;
            let pw = self.new_strength.call(p, str_amt);
            let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, str_amt);
            add_to_top(g, Action::ApplyPower(a));
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p))]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/LimitBreakAction.java:19-27): without Strength nothing is
    //! queued; a negative Strength is doubled like a positive one (`new StrengthPower(p,
    //! strAmt)` with the current amount, to the top), which lockstep cannot reach while no
    //! ported content lowers the player's Strength.

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::generated::enums::PowerType;
    use crate::generated::ids::EncounterId;
    use crate::powers::strength_power;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game(strength: Option<i32>) -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        if let Some(amount) = strength {
            let r = g
                .powers
                .alloc(strength_power::new(Creature::Player, amount));
            g.player.c.powers.push(r);
        }
        // Something already queued, to see where the action queues.
        g.am.actions
            .push_back(Action::cosmetic(CosmeticClass::Wait));
        g
    }

    fn limit_break() -> Action {
        Action::LimitBreak(LimitBreakAction::new(PowerCtor(strength_power::new)))
    }

    #[test]
    fn without_strength_nothing_is_queued() {
        let mut g = game(None);
        let mut a = limit_break();
        while !a.is_done() {
            a.update(&mut g);
        }
        assert_eq!(g.am.actions.len(), 1);
        assert!(g.player.c.powers.is_empty());
    }

    /// `new StrengthPower(p, -2)` is a DEBUFF (its type follows the sign,
    /// J:powers/StrengthPower.java:79-88), queued to the top with stack amount -2, on the first
    /// call only; applied, it stacks onto the existing Strength (`stackPower`, :41-58).
    #[test]
    fn negative_strength_is_doubled() {
        let mut g = game(Some(-2));
        let mut a = limit_break();
        a.update(&mut g);
        assert_eq!(g.am.actions.len(), 2);
        let Action::ApplyPower(ap) = &g.am.actions[0] else {
            panic!("ApplyPowerAction to the top, got {:?}", g.am.actions[0]);
        };
        assert_eq!(
            (ap.base.target, ap.base.source, ap.base.amount),
            (Some(Creature::Player), Some(Creature::Player), -2)
        );
        let pw = &g.powers[ap.power_to_apply];
        assert_eq!(
            (pw.id, pw.owner, pw.amount, pw.ty),
            (PowerId::Strength, Creature::Player, -2, PowerType::Debuff)
        );
        while !a.is_done() {
            a.update(&mut g);
        }
        assert_eq!(g.am.actions.len(), 2, "only the first call queues");
        let mut ap = g.am.actions.pop_front().unwrap();
        while !ap.is_done() {
            ap.update(&mut g);
        }
        assert_eq!(g.player.c.powers.len(), 1);
        let s = get_power(&g, Creature::Player, PowerId::Strength).unwrap();
        assert_eq!(g.powers[s].amount, -4);
    }
}
