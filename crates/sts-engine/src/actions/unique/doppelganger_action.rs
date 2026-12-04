//! Java: com/megacrit/cardcrawl/actions/unique/DoppelgangerAction.java   [CALLS(single)]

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
use crate::powers::{draw_card_next_turn_power, energized_power};

/// `DoppelgangerAction` (a leaf action: `Action::Doppelganger`).
#[derive(Clone, Debug, PartialEq)]
pub struct DoppelgangerAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:12).
    pub free_to_play_once: bool,
    /// `boolean upgraded` (:13).
    pub upgraded: bool,
    /// `AbstractPlayer p` (:14).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:15).
    pub energy_on_use: i32,
}

impl DoppelgangerAction {
    /// `new DoppelgangerAction(p, upgraded, freeToPlayOnce, energyOnUse)` (:17-24).
    pub fn new(
        p: Option<Creature>,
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
        DoppelgangerAction {
            base,
            free_to_play_once,
            upgraded,
            p,
            energy_on_use,
        }
    }
}

impl LeafActionClass for DoppelgangerAction {
    /// Ported in full: the X-cost pattern of `WhirlwindAction` (its module docs).
    const PORTED: bool = true;
}

impl ActionClass for DoppelgangerAction {
    const CLASS: &'static str = "actions.unique.DoppelgangerAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 35 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("upgraded", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:27-51).
    fn update(&mut self, g: &mut Game) {
        // :28-31, `EnergyPanel.totalCount` unless the card recorded `energyOnUse`.
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        // :33-36, `p.hasRelic("Chemical X")`.
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX.
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        // :38-40
        if self.upgraded {
            effect = effect.wrapping_add(1);
        }
        // :42-48
        if effect > 0 {
            // :43
            let e = energized_power::new(self.p.expect("the player"), effect);
            let a = ApplyPowerAction::new(g, self.p, self.p, e, effect);
            add_to_bottom(g, Action::ApplyPower(a));
            // :44
            let d = draw_card_next_turn_power::new(self.p.expect("the player"), effect);
            let a = ApplyPowerAction::new(g, self.p, self.p, d, effect);
            add_to_bottom(g, Action::ApplyPower(a));
            if !self.free_to_play_once {
                // :46, `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        // :50
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.free_to_play_once),
            Value::Bool(self.upgraded),
            cx.creature(self.p),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/DoppelgangerAction.java:27-51): `energyOnUse == -1` (the
    //! card's own default, which the card queue always overwrites,
    //! J:actions/GameActionManager.java:233, so lockstep never reaches it) reads
    //! `EnergyPanel.totalCount`; the upgrade adds one; `effect` 0 does nothing; the free branch
    //! keeps the energy.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(energy: i32, upgraded: bool, free: bool, energy_on_use: i32) -> (Vec<i32>, i32) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g.player.energy = energy;
        let mut a = Action::Doppelganger(DoppelgangerAction::new(
            Some(Creature::Player),
            upgraded,
            free,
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
        assert_eq!(run(2, false, false, -1), (vec![2, 2], 0));
        assert_eq!(run(2, true, false, -1), (vec![3, 3], 0));
        // energyOnUse wins over totalCount; the whole panel is spent.
        assert_eq!(run(4, false, false, 1), (vec![1, 1], 0));
        // free to play once: the energy stays.
        assert_eq!(run(4, false, true, 1), (vec![1, 1], 4));
        // effect 0 does nothing, not even spend.
        assert_eq!(run(0, false, false, -1), (vec![], 0));
    }
}
