//! Java: com/megacrit/cardcrawl/actions/unique/MalaiseAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::{strength_power, weak_power};

/// `MalaiseAction` (a leaf action: `Action::Malaise`).
#[derive(Clone, Debug, PartialEq)]
pub struct MalaiseAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:13).
    pub free_to_play_once: bool,
    /// `boolean upgraded` (:14).
    pub upgraded: bool,
    /// `AbstractPlayer p` (:15).
    pub p: Option<Creature>,
    /// `AbstractMonster m` (:16).
    pub m: Option<Creature>,
    /// `int energyOnUse` (:17).
    pub energy_on_use: i32,
}

impl MalaiseAction {
    /// `new MalaiseAction(p, m, upgraded, freeToPlayOnce, energyOnUse)` (:19-27).
    pub fn new(
        p: Option<Creature>,
        m: Option<Creature>,
        upgraded: bool,
        free_to_play_once: bool,
        energy_on_use: i32,
    ) -> Self {
        // SPECIAL, XFAST, no `setValues` (the base target and source stay null).
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        MalaiseAction {
            base,
            free_to_play_once,
            upgraded,
            p,
            m,
            energy_on_use,
        }
    }
}

impl LeafActionClass for MalaiseAction {
    /// Ported in full: the X-cost pattern of `WhirlwindAction` (its module docs).
    const PORTED: bool = true;
}

impl ActionClass for MalaiseAction {
    const CLASS: &'static str = "actions.unique.MalaiseAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 47 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("upgraded", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:30-54).
    fn update(&mut self, g: &mut Game) {
        // :31-34, `EnergyPanel.totalCount` unless the card recorded `energyOnUse`.
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        // :36-39, `p.hasRelic("Chemical X")`.
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX.
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        // :41-43
        if self.upgraded {
            effect = effect.wrapping_add(1);
        }
        // :45-51
        if effect > 0 {
            let m = self.m.expect("MalaiseAction targets an enemy");
            // :46, `new StrengthPower(m, -effect)`, amount `-effect`.
            let s = strength_power::new(m, effect.wrapping_neg());
            let a = ApplyPowerAction::new(g, Some(m), self.p, s, effect.wrapping_neg());
            add_to_bottom(g, Action::ApplyPower(a));
            // :47, `new WeakPower(m, effect, false)`, amount `effect`.
            let w = weak_power::new(m, effect, false);
            let a = ApplyPowerAction::new(g, Some(m), self.p, w, effect);
            add_to_bottom(g, Action::ApplyPower(a));
            if !self.free_to_play_once {
                // :49, `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.free_to_play_once),
            Value::Bool(self.upgraded),
            cx.creature(self.p),
            cx.creature(self.m),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/MalaiseAction.java:30-54): `energyOnUse == -1` (the card's
    //! own default, which the card queue always overwrites, J:actions/GameActionManager.java:233,
    //! so lockstep never reaches it) reads `EnergyPanel.totalCount`; the upgrade adds one.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::monsters::MonRef;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(energy: i32, upgraded: bool, energy_on_use: i32) -> (Vec<i32>, i32) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g.player.energy = energy;
        let m = Some(Creature::Monster(MonRef(0)));
        let mut a = Action::Malaise(MalaiseAction::new(
            Some(Creature::Player),
            m,
            upgraded,
            false,
            energy_on_use,
        ));
        a.update(&mut g);
        assert!(a.is_done(), "done on its one call");
        let amounts =
            g.am.actions
                .iter()
                .map(|a| match a {
                    Action::ApplyPower(ap) => ap.base.amount,
                    other => panic!("unexpected {}", other.class()),
                })
                .collect();
        (amounts, g.player.energy)
    }

    #[test]
    fn energy_on_use_minus_one_reads_total_count() {
        assert_eq!(run(2, false, -1), (vec![-2, 2], 0));
        assert_eq!(run(2, true, -1), (vec![-3, 3], 0));
        // energyOnUse wins over totalCount; the whole panel is spent.
        assert_eq!(run(4, false, 1), (vec![-1, 1], 0));
        // effect 0 does nothing, not even spend.
        assert_eq!(run(0, false, -1), (vec![], 0));
    }
}
