//! Java: com/megacrit/cardcrawl/actions/unique/BaneAction.java   [CALLS(single)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::monsters::{self, monster_group};

/// `DURATION` (:12) and the constructor's literal 0.01F (:22), the first-call guard's (:31).
const DURATION: f32 = 0.01;

/// `BaneAction` (a leaf action: `Action::Bane`).
#[derive(Clone, Debug, PartialEq)]
pub struct BaneAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:11).
    pub info: DamageInfo,
    /// `AbstractMonster m` (:14).
    pub m: Option<Creature>,
}

impl BaneAction {
    /// `new BaneAction(target, info)` (:16-23).
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        // :18 `setValues(target, info)` (the 0.5 s duration, the amount), then :20-22: DAMAGE,
        // `attackEffect` (cosmetic) and the 0.01F duration.
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        BaneAction {
            base,
            info,
            m: target,
        }
    }
}

impl LeafActionClass for BaneAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for BaneAction {
    const CLASS: &'static str = "actions.unique.BaneAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 44 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("m", FieldType::Creature),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-53).
    fn update(&mut self, g: &mut Game) {
        // :27-29
        let Some(target) = self.base.target else {
            self.base.is_done = true;
            return;
        };
        // :30, `this.m.hasPower("Poison")`: `m` is the constructor's target, never null here.
        let m = self.m.expect("BaneAction dereferences m");
        if has_power(g, m, PowerId::Poison) {
            // :31
            if self.base.duration == DURATION && g.core(target).hp > 0 {
                // :32, `info.owner.isDying`
                let owner = self.info.owner.expect("DamageInfo.owner is dereferenced");
                if self.info.ty != DamageType::Thorns && g.core(owner).is_dying {
                    self.base.is_done = true;
                    return;
                }
                // :37 FlashAtkImgEffect: cosmetic
            }
            self.base.tick_duration();
            // :41
            if self.base.is_done && g.core(target).hp > 0 {
                // :42, `target.damage(info)`: it may write the info object (IntangiblePlayer),
                // which the action owns.
                match target {
                    Creature::Player => {
                        crate::characters::abstract_player::damage(g, &mut self.info)
                    }
                    Creature::Monster(mr) => monsters::damage(g, mr, &mut self.info),
                }
                // :43-45
                if monster_group::are_monsters_basically_dead(g) {
                    game_action_manager::clear_post_combat_actions(g);
                }
                // :47, `new WaitAction(0.1F)`
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
            }
        } else {
            // :49-51
            self.base.is_done = true;
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info), cx.creature(self.m)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/BaneAction.java:27-29, :32-35): a null target, and a dying
    //! owner that is not THORNS; lockstep cannot reach either (the card always has a target and
    //! a dying player ends the combat).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g
    }

    #[test]
    fn a_null_target_is_done_at_once() {
        let mut g = game();
        let info = DamageInfo::normal(Some(Creature::Player), 7);
        let mut a = BaneAction::new(None, info);
        a.update(&mut g);
        assert!(a.base.is_done);
    }

    #[test]
    fn an_unpoisoned_target_takes_nothing_and_a_dying_owner_ends_it() {
        let mut g = game();
        let m = g.mons.list[0].r;
        let hp = g.mons.get(m).c.hp;
        let info = DamageInfo::normal(Some(Creature::Player), 7);
        let mut a = BaneAction::new(Some(Creature::Monster(m)), info);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(g.mons.get(m).c.hp, hp, "no Poison, no hit");

        // Poisoned, but the owner is dying and the type is not THORNS: done, no hit.
        let pw = crate::powers::poison_power::new(Creature::Monster(m), Creature::Player, 3);
        let p = g.powers.alloc(pw);
        g.mons.get_mut(m).c.powers.push(p);
        g.core_mut(Creature::Player).is_dying = true;
        let mut a = BaneAction::new(Some(Creature::Monster(m)), info);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(g.mons.get(m).c.hp, hp);
    }
}
