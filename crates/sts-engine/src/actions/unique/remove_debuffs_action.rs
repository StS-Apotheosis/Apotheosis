//! Java: com/megacrit/cardcrawl/actions/unique/RemoveDebuffsAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;

#[derive(Clone, Debug, PartialEq)]
pub struct RemoveDebuffsAction {
    pub base: ActionBase,
    pub c: Creature,
}

impl RemoveDebuffsAction {
    /// `new RemoveDebuffsAction(c)` (:11-14): the duration only (`actionType` stays null).
    pub fn new(c: Creature) -> Self {
        let base = ActionBase {
            duration: 0.5,
            ..ActionBase::default()
        };
        RemoveDebuffsAction { base, c }
    }
}

impl ActionClass for RemoveDebuffsAction {
    const CLASS: &'static str = "actions.unique.RemoveDebuffsAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("c", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-25): one `RemoveSpecificPowerAction(c, c, p.ID)` per debuff, each to the
    /// top (so they run in reverse list order), by ID.
    fn update(&mut self, g: &mut Game) {
        let c = self.c;
        // An enhanced-for over `c.powers` (:18-22).
        let mut i = 0;
        while i < g.core(c).powers.len() {
            let cme_len = g.core(c).powers.len();
            let p = g.core(c).powers[i];
            if g.powers[p].ty == PowerType::Debuff {
                let id = g.powers[p].id;
                let a = RemoveSpecificPowerAction::by_id(Some(c), Some(c), id);
                add_to_top(g, Action::RemoveSpecificPower(a));
            }
            i += 1;
            crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.c))]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/RemoveDebuffsAction.java:16-25; its one user, Orange
    //! Pellets, is not ported): what it queues, which lockstep cannot reach yet.

    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::powers::{artifact_power, strength_power, weak_power};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A power is a debuff by its `type` (a negative Strength is one, StrengthPower.java:79-88);
    /// each debuff gets a `RemoveSpecificPowerAction(c, c, ID)` to the top, so they end up in
    /// reverse list order, ahead of what was queued; buffs stay.
    #[test]
    fn one_remove_by_id_per_debuff_to_the_top() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let queued = g.am.actions.len();
        let p = Creature::Player;
        for pw in [
            weak_power::new(p, 1, true),
            artifact_power::new(p, 1),
            strength_power::new(p, -1),
        ] {
            let r = g.powers.alloc(pw);
            g.player.c.powers.push(r);
        }
        let mut a = Action::RemoveDebuffs(RemoveDebuffsAction::new(p));
        a.update(&mut g);
        assert!(a.is_done());
        assert_eq!(g.am.actions.len(), queued + 2);
        let remove = |id| {
            Action::RemoveSpecificPower(RemoveSpecificPowerAction::by_id(Some(p), Some(p), id))
        };
        assert_eq!(g.am.actions[0], remove(PowerId::Strength));
        assert_eq!(g.am.actions[1], remove(PowerId::Weakened));
        assert_eq!(
            g.player.c.powers.len(),
            3,
            "the action itself removes nothing"
        );
    }
}
