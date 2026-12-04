//! Java: com/megacrit/cardcrawl/actions/common/LoseHPAction.java   [CALLS(multi)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::{self, monster_group};

/// `DURATION` = 0.33F (:12), the constructor's literal.
const DURATION: f32 = 0.33;

#[derive(Clone, Debug, PartialEq)]
pub struct LoseHPAction {
    pub base: ActionBase,
}

impl LoseHPAction {
    /// `new LoseHPAction(target, source, amount[, effect])` (:14-23). `attackEffect` is cosmetic.
    pub fn new(target: Option<Creature>, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        LoseHPAction { base }
    }
}

impl ActionClass for LoseHPAction {
    const CLASS: &'static str = "actions.common.LoseHPAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-42).
    fn update(&mut self, g: &mut Game) {
        // :27-29 `duration == 0.33F && target.currentHealth > 0` → FlashAtkImgEffect: cosmetic
        self.base.tick_duration();
        if self.base.is_done {
            let t = self
                .base
                .target
                .expect("LoseHPAction dereferences its target");
            let mut info = DamageInfo::new(self.base.source, self.base.amount, DamageType::HpLoss);
            match t {
                Creature::Player => abstract_player::damage(g, &mut info),
                Creature::Monster(m) => monsters::damage(g, m, &mut info),
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            // !FAST_MODE → WaitAction: FAST_MODE is pinned on.
        }
    }
}
