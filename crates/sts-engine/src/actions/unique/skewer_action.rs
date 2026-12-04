//! Java: com/megacrit/cardcrawl/actions/unique/SkewerAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `SkewerAction` (a leaf action: `Action::Skewer`).
#[derive(Clone, Debug, PartialEq)]
pub struct SkewerAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:12).
    pub free_to_play_once: bool,
    /// `int damage` (:13).
    pub damage: i32,
    /// `AbstractPlayer p` (:14).
    pub p: Option<Creature>,
    /// `AbstractMonster m` (:15).
    pub m: Option<Creature>,
    /// `DamageInfo.DamageType damageTypeForTurn` (:16).
    pub damage_type_for_turn: DamageType,
    /// `int energyOnUse` (:17).
    pub energy_on_use: i32,
}

impl SkewerAction {
    /// `new SkewerAction(p, m, damage, damageTypeForTurn, freeToPlayOnce, energyOnUse)` (:19-28).
    pub fn new(
        p: Option<Creature>,
        m: Option<Creature>,
        damage: i32,
        damage_type_for_turn: DamageType,
        free_to_play_once: bool,
        energy_on_use: i32,
    ) -> Self {
        // SPECIAL, XFAST, no `setValues` (the base target and source stay null).
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        SkewerAction {
            base,
            free_to_play_once,
            damage,
            p,
            m,
            damage_type_for_turn,
            energy_on_use,
        }
    }
}

impl LeafActionClass for SkewerAction {
    /// Ported in full: the X-cost pattern of `WhirlwindAction` (its module docs).
    const PORTED: bool = true;
}

impl ActionClass for SkewerAction {
    const CLASS: &'static str = "actions.unique.SkewerAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 63 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("damage", FieldType::Int),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("damageTypeForTurn", FieldType::Enum),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:31-53).
    fn update(&mut self, g: &mut Game) {
        // :32-35, `EnergyPanel.totalCount` unless the card recorded `energyOnUse`.
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        // :37-40, `p.hasRelic("Chemical X")`.
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX.
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        // :42-50
        if effect > 0 {
            for _ in 0..effect {
                // :44, a new DamageInfo per hit; attackEffect BLUNT_LIGHT: cosmetic.
                let info = DamageInfo::new(self.p, self.damage, self.damage_type_for_turn);
                let a = DamageAction::new(g, self.m, DamageInfoRef::Owned(info));
                add_to_bottom(g, Action::Damage(a));
            }
            if !self.free_to_play_once {
                // :48, `p.energy.use(EnergyPanel.totalCount)`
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
            Value::Int(self.damage as i64),
            cx.creature(self.p),
            cx.creature(self.m),
            Value::str(self.damage_type_for_turn.java_name()),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/SkewerAction.java:31-53): `energyOnUse == -1` (the card's
    //! own default, which the card queue always overwrites, J:actions/GameActionManager.java:233,
    //! so lockstep never reaches it) reads `EnergyPanel.totalCount`.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::monsters::MonRef;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(energy: i32, free: bool, energy_on_use: i32) -> (usize, i32) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g.player.energy = energy;
        let mut a = Action::Skewer(SkewerAction::new(
            Some(Creature::Player),
            Some(Creature::Monster(MonRef(0))),
            7,
            DamageType::Normal,
            free,
            energy_on_use,
        ));
        a.update(&mut g);
        assert!(a.is_done(), "done on its one call");
        assert!(g.am.actions.iter().all(|a| matches!(a, Action::Damage(_))));
        (g.am.actions.len(), g.player.energy)
    }

    #[test]
    fn energy_on_use_minus_one_reads_total_count() {
        assert_eq!(run(3, false, -1), (3, 0));
        assert_eq!(run(3, true, -1), (3, 3));
        assert_eq!(run(4, false, 2), (2, 0));
        assert_eq!(run(0, false, -1), (0, 0));
    }
}
