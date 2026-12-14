//! Java: com/megacrit/cardcrawl/actions/watcher/FearNoEvilAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::StanceId;

/// `FearNoEvilAction` (a leaf action: `Action::FearNoEvil`).
#[derive(Clone, Debug, PartialEq)]
pub struct FearNoEvilAction {
    pub base: ActionBase,
    /// `AbstractMonster m` (:9).
    pub m: Option<Creature>,
    /// `DamageInfo info` (:10).
    pub info: DamageInfo,
}

impl FearNoEvilAction {
    /// `new FearNoEvilAction(m, info)` (:12-15).
    pub fn new(m: Option<Creature>, info: DamageInfo) -> Self {
        FearNoEvilAction {
            base: ActionBase::default(),
            m,
            info,
        }
    }
}

impl LeafActionClass for FearNoEvilAction {
    /// Everything it creates (ChangeStanceAction, CalmStance, DamageAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for FearNoEvilAction {
    const CLASS: &'static str = "actions.watcher.FearNoEvilAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 68 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("info", FieldType::DamageInfo),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-31).
    /// Calm (at the top) when the monster's intent is one of the four attacks, whatever its
    /// state now; then the hit at the top, so the hit resolves first.
    fn update(&mut self, g: &mut Game) {
        // Not Java (`crate::world`): the intent read below, when a world may have sampled it.
        // Its result shows as the stance, unless the player stands in Calm already (the change
        // to the same stance does nothing): there, under Runic Dome, the player learns whether
        // the intent is an attack (`crate::move_dist::learned`).
        if let Some(m) = self.m.and_then(|m| m.monster()) {
            crate::world::mark_move_read(g, m);
            if g.player.stance.id() != StanceId::Calm {
                let attack = |i: Intent| {
                    matches!(
                        i,
                        Intent::Attack
                            | Intent::AttackBuff
                            | Intent::AttackDebuff
                            | Intent::AttackDefend
                    )
                };
                let attacks = attack(g.mons.get(m).intent);
                crate::move_dist::learned(g, m, attacks, |mv| attack(mv.intent));
            }
        }
        if let Some(m) = self.m {
            let intent = g
                .mons
                .get(
                    m.monster()
                        .expect("FearNoEvilAction.m is an AbstractMonster"),
                )
                .intent;
            if matches!(
                intent,
                Intent::Attack | Intent::AttackBuff | Intent::AttackDebuff | Intent::AttackDefend
            ) {
                // :26
                add_to_top(
                    g,
                    Action::ChangeStance(ChangeStanceAction::new(StanceId::Calm)),
                );
            }
        }
        // :29 SLASH_HEAVY is cosmetic; the DamageAction holds the same info object.
        let a = DamageAction::new(g, self.m, DamageInfoRef::Owned(self.info));
        add_to_top(g, Action::Damage(a));
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.m), cx.damage_info(&self.info)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/watcher/FearNoEvilAction.java:19-30): with a null monster no
    //! intent is read and only the hit is queued; with an attacking one, Calm goes to the top
    //! first and the hit above it.

    use super::*;
    use crate::actions::ActionClass;
    use crate::generated::enums::DamageType;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn fight() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::JawWorm);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    fn info() -> DamageInfo {
        DamageInfo::new(Some(Creature::Player), 8, DamageType::Normal)
    }

    #[test]
    fn a_null_monster_queues_the_hit_alone() {
        let mut g = fight();
        g.am.actions.clear();
        let mut a = FearNoEvilAction::new(None, info());
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(g.am.actions.len(), 1);
        assert!(matches!(g.am.actions[0], Action::Damage(_)));
    }

    #[test]
    fn an_attack_intent_queues_calm_below_the_hit() {
        for (intent, calm) in [
            (Intent::Attack, true),
            (Intent::AttackBuff, true),
            (Intent::AttackDebuff, true),
            (Intent::AttackDefend, true),
            (Intent::Buff, false),
            (Intent::Defend, false),
        ] {
            let mut g = fight();
            g.am.actions.clear();
            let m = g.mons.list[0].r;
            g.mons.get_mut(m).intent = intent;
            let mut a = FearNoEvilAction::new(Some(Creature::Monster(m)), info());
            a.update(&mut g);
            assert!(matches!(g.am.actions[0], Action::Damage(_)), "{intent:?}");
            assert_eq!(g.am.actions.len(), if calm { 2 } else { 1 }, "{intent:?}");
            if calm {
                assert!(matches!(g.am.actions[1], Action::ChangeStance(_)));
            }
        }
    }
}
