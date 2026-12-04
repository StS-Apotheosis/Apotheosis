//! Java: com/megacrit/cardcrawl/actions/defect/SunderAction.java   [CALLS(first)]

use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::{self, add_to_bottom};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FASTER;
use crate::monsters::{self, monster_group};

/// `SunderAction` (a leaf action: `Action::Sunder`).
#[derive(Clone, Debug, PartialEq)]
pub struct SunderAction {
    pub base: ActionBase,
    /// `int energyGainAmt` (:13).
    pub energy_gain_amt: i32,
    /// `DamageInfo info` (:14).
    pub info: DamageInfo,
}

impl SunderAction {
    /// `new SunderAction(target, info, energyAmt)` (:16-22).
    pub fn new(target: Option<Creature>, info: DamageInfo, energy_amt: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info); // :18
        base.action_type = Some(ActionType::Damage); // :20
        base.duration = ACTION_DUR_FASTER; // :21
        SunderAction {
            base,
            energy_gain_amt: energy_amt,
            info,
        }
    }
}

impl LeafActionClass for SunderAction {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for SunderAction {
    const CLASS: &'static str = "actions.defect.SunderAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 26 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("energyGainAmt", FieldType::Int),
        FieldDecl::new("info", FieldType::DamageInfo),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-39).
    ///
    /// No `shouldCancelAction`: the hit lands whatever the target's state. The kill test is
    /// `isDying || currentHealth <= 0` (no half-dead or Minion check, unlike FeedAction).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FASTER
            && let Some(t) = self.base.target
        {
            // FlashAtkImgEffect: cosmetic
            // `target.damage(info)` may write the info object (IntangiblePlayer): it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let m = t
                .monster()
                .expect("SunderAction casts its target to AbstractMonster");
            let k = &g.mons.get(m).c;
            if k.is_dying || k.hp <= 0 {
                add_to_bottom(
                    g,
                    Action::GainEnergy(GainEnergyAction::new(self.energy_gain_amt)),
                );
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
        self.base.tick_duration();
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.energy_gain_amt as i64),
            cx.damage_info(&self.info),
        ]
    }
}
