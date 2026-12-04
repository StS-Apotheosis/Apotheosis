//! Java: com/megacrit/cardcrawl/actions/watcher/IndignationAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::StanceId;
use crate::powers::vulnerable_power;

/// `IndignationAction` (a leaf action: `Action::Indignation`).
#[derive(Clone, Debug, PartialEq)]
pub struct IndignationAction {
    pub base: ActionBase,
}

impl IndignationAction {
    /// `new IndignationAction(amount)` (:10-12).
    pub fn new(amount: i32) -> Self {
        let base = ActionBase {
            amount,
            ..ActionBase::default()
        };
        IndignationAction { base }
    }
}

impl LeafActionClass for IndignationAction {
    /// Everything it creates (ApplyPowerAction, VulnerablePower, ChangeStanceAction,
    /// WrathStance) is ported.
    const PORTED: bool = true;
}

impl ActionClass for IndignationAction {
    const CLASS: &'static str = "actions.watcher.IndignationAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 52 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-29).
    /// In Wrath, Vulnerable for each monster of the room's list in turn, dead or alive (the
    /// action skips a dead or escaped target); else Wrath. Both at the bottom.
    fn update(&mut self, g: &mut Game) {
        if g.player.stance.id() == StanceId::Wrath {
            // :17 an enhanced-for over `monsters.monsters`.
            let mut i = 0;
            while i < g.mons.list.len() {
                let cme_len = g.mons.list.len();
                let mo = Creature::Monster(g.mons.list[i].r);
                let amount = self.base.amount;
                // :18-22 `isFast = true` changes nothing under FAST_MODE; the effect NONE.
                let v = vulnerable_power::new(g, mo, amount, false);
                let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), v, amount);
                add_to_bottom(g, Action::ApplyPower(a));
                i += 1;
                crate::cme_guard!(cme_len, g.mons.list.len(), i);
            }
        } else {
            // :25
            add_to_bottom(
                g,
                Action::ChangeStance(ChangeStanceAction::new(StanceId::Wrath)),
            );
        }
        self.base.is_done = true;
    }
}
