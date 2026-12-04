//! Java: com/megacrit/cardcrawl/actions/common/DamageAction.java   [CALLS(multi)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfoRef;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::{self, monster_group};

#[derive(Clone, Debug, PartialEq)]
pub struct DamageAction {
    pub base: ActionBase,
    pub info: DamageInfoRef,
    pub gold_amount: i32,
}

/// `DURATION` = the literal 0.1F of the first-call guard (:17, :59).
const DURATION: f32 = 0.1;

impl DamageAction {
    /// `new DamageAction(target, info, effect)` (:22-28). `attackEffect` is cosmetic.
    pub fn new(g: &Game, target: Option<Creature>, info: DamageInfoRef) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info.get(g));
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        DamageAction {
            base,
            info,
            gold_amount: 0,
        }
    }

    /// `new DamageAction(target, info, stealGoldAmount)` (:30-33): the three-argument form with
    /// SLASH_DIAGONAL (cosmetic), then `goldAmount` (Looter, Mugger).
    pub fn new_steal_gold(
        g: &Game,
        target: Option<Creature>,
        info: DamageInfoRef,
        steal_gold_amount: i32,
    ) -> Self {
        let mut a = Self::new(g, target, info);
        a.gold_amount = steal_gold_amount;
        a
    }

    /// `stealGold()` (:93-111): if the target has gold, `goldAmount` is clamped to it and taken
    /// from it (`GOLD_JINGLE` and the `GainPennyEffect` per coin are cosmetic: a monster's `gold`
    /// is never read, DESIGN §4.7).
    fn steal_gold(&mut self, g: &mut Game) {
        let t = self
            .base
            .target
            .expect("not cancelled, so the target exists");
        if g.core(t).gold != 0 {
            if g.core(t).gold < self.gold_amount {
                self.gold_amount = g.core(t).gold;
            }
            let c = g.core_mut(t);
            c.gold = c.gold.wrapping_sub(self.gold_amount);
        }
    }
}

impl ActionClass for DamageAction {
    const CLASS: &'static str = "actions.common.DamageAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("goldAmount", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:54-91).
    fn update(&mut self, g: &mut Game) {
        let info = self.info.get(g);
        if self.base.should_cancel_action(g) && info.ty != DamageType::Thorns {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == DURATION {
            let owner = info
                .owner
                .expect("DamageInfo.owner is dereferenced here in Java");
            if info.ty != DamageType::Thorns && (g.core(owner).is_dying || g.core(owner).half_dead)
            {
                self.base.is_done = true;
                return;
            }
            // FlashAtkImgEffect: cosmetic
            if self.gold_amount != 0 {
                self.steal_gold(g);
            }
        }
        self.base.tick_duration();
        if self.base.is_done {
            // POISON/FIRE tint: cosmetic
            let mut info = self.info.get(g);
            match self
                .base
                .target
                .expect("not cancelled, so the target exists")
            {
                Creature::Player => abstract_player::damage(g, &mut info),
                Creature::Monster(m) => monsters::damage(g, m, &mut info),
            }
            // `damage()` may write the info object (IntangiblePlayer sets output = 1): write it
            // back to wherever the object lives.
            match &mut self.info {
                DamageInfoRef::Owned(i) => *i = info,
                DamageInfoRef::MonsterMove { m, idx } => {
                    if let Some(pos) = g.mons.position(*m) {
                        g.mons.list[pos].damage[*idx] = info;
                    }
                }
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            // !skipWait && !FAST_MODE → WaitAction: FAST_MODE is pinned on.
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.damage_info(&self.info.get(cx.g)),
            Value::Int(self.gold_amount as i64),
        ]
    }
}
