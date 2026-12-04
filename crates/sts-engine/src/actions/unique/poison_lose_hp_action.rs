//! Java: com/megacrit/cardcrawl/actions/unique/PoisonLoseHpAction.java   [CALLS(multi)]
//!
//! Only PoisonPower queues it, and no Ironclad source applies poison (the slimes' constructors
//! take a poison amount, which every caller passes as 0; the Poison Potion is the Silent's), so
//! lockstep never reaches it: its branches are pinned by Java-cited unit tests
//! (`tests/it/m2_potions.rs`), and PoisonPower stays unflipped.

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, RoomPhase};
use crate::generated::ids::PowerId;
use crate::monsters::{self, monster_group};

/// `DURATION` = 0.33F (:13).
const DURATION: f32 = 0.33;

#[derive(Clone, Debug, PartialEq)]
pub struct PoisonLoseHpAction {
    pub base: ActionBase,
}

impl PoisonLoseHpAction {
    /// `new PoisonLoseHpAction(target, source, amount, effect)` (:15-20); the attack effect is
    /// display.
    pub fn new(target: Option<Creature>, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        PoisonLoseHpAction { base }
    }
}

impl ActionClass for PoisonLoseHpAction {
    const CLASS: &'static str = "actions.unique.PoisonLoseHpAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-59).
    fn update(&mut self, g: &mut Game) {
        if g.room.phase != RoomPhase::Combat {
            self.base.is_done = true;
            return;
        }
        let t = self
            .base
            .target
            .expect("PoisonLoseHpAction dereferences its target");
        // :27-29 FlashAtkImgEffect on the first call: display
        self.base.tick_duration();
        if self.base.is_done {
            if g.core(t).hp > 0 {
                // tint: display
                let mut info =
                    DamageInfo::new(self.base.source, self.base.amount, DamageType::HpLoss);
                match t {
                    Creature::Player => abstract_player::damage(g, &mut info),
                    Creature::Monster(m) => monsters::damage(g, m, &mut info),
                }
                // :36-41 poisonKillCount and the PLAGUE achievement: not modelled
            }
            if let Some(p) = get_power(g, t, PowerId::Poison) {
                g.powers[p].amount -= 1;
                if g.powers[p].amount == 0 {
                    // `target.powers.remove(p)`: the list removal alone.
                    let list = &mut g.core_mut(t).powers;
                    if let Some(i) = list.iter().position(|&x| x == p) {
                        list.remove(i);
                    }
                }
                // else updateDescription: text
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        }
    }
}
