//! Java: com/megacrit/cardcrawl/actions/defect/ReinforcedBodyAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::int_list;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::damage_arrays::MultiDamage;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `ReinforcedBodyAction` (a leaf action: `Action::ReinforcedBody`).
#[derive(Clone, Debug, PartialEq)]
pub struct ReinforcedBodyAction {
    pub base: ActionBase,
    /// `int[] multiDamage` (:10).
    pub multi_damage: Option<MultiDamage>,
    /// `boolean freeToPlayOnce` (:11).
    pub free_to_play_once: bool,
    /// `AbstractPlayer p` (:12).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:13).
    pub energy_on_use: i32,
}

impl ReinforcedBodyAction {
    /// `new ReinforcedBodyAction(p, amount, freeToPlayOnce, energyOnUse)` (:15-22).
    pub fn new(
        p: Option<Creature>,
        amount: i32,
        free_to_play_once: bool,
        energy_on_use: i32,
    ) -> Self {
        // SPECIAL, XFAST, no `setValues` (the base target and source stay null); `multiDamage`
        // is never assigned (null).
        let base = ActionBase {
            amount,
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        ReinforcedBodyAction {
            base,
            multi_damage: None,
            free_to_play_once,
            p,
            energy_on_use,
        }
    }
}

impl LeafActionClass for ReinforcedBodyAction {
    /// Ported in full: the X-cost pattern of `WhirlwindAction` (its module docs).
    const PORTED: bool = true;
}

impl ActionClass for ReinforcedBodyAction {
    const CLASS: &'static str = "actions.defect.ReinforcedBodyAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 75 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("multiDamage", FieldType::IntList),
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-47).
    fn update(&mut self, g: &mut Game) {
        // :26-29, `EnergyPanel.totalCount` unless the card recorded `energyOnUse`.
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        // :31-34, `p.hasRelic("Chemical X")`.
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX.
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        // :36-44
        if effect > 0 {
            for _ in 0..effect {
                // :38, `new GainBlockAction(p, p, amount)`.
                let a = GainBlockAction::new(self.p, self.p, self.base.amount);
                add_to_bottom(g, Action::GainBlock(a));
            }
            if !self.free_to_play_once {
                // :42, `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            int_list(cx, self.multi_damage),
            Value::Bool(self.free_to_play_once),
            cx.creature(self.p),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/defect/ReinforcedBodyAction.java:25-47): `energyOnUse == -1` (the
    //! card's own default, which the card queue always overwrites, J:actions/GameActionManager.java:233,
    //! so lockstep never reaches it) reads `EnergyPanel.totalCount`.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(energy: i32, energy_on_use: i32, free: bool) -> (Vec<i32>, i32) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g.player.energy = energy;
        let mut a = Action::ReinforcedBody(ReinforcedBodyAction::new(
            Some(Creature::Player),
            7,
            free,
            energy_on_use,
        ));
        a.update(&mut g);
        assert!(a.is_done(), "done on its one call");
        let amounts =
            g.am.actions
                .iter()
                .map(|a| match a {
                    Action::GainBlock(b) => {
                        assert_eq!(b.base.target, Some(Creature::Player));
                        assert_eq!(b.base.source, Some(Creature::Player));
                        b.base.amount
                    }
                    other => panic!("unexpected {}", other.class()),
                })
                .collect();
        (amounts, g.player.energy)
    }

    #[test]
    fn energy_on_use_minus_one_reads_total_count() {
        assert_eq!(run(2, -1, false), (vec![7, 7], 0));
        // energyOnUse wins over totalCount; the whole panel is spent.
        assert_eq!(run(4, 1, false), (vec![7], 0));
        // free to play: nothing spent.
        assert_eq!(run(3, -1, true), (vec![7, 7, 7], 3));
        // effect 0 does nothing, not even spend.
        assert_eq!(run(0, -1, false), (vec![], 0));
    }
}
