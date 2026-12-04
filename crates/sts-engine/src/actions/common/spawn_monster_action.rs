//! Java: com/megacrit/cardcrawl/actions/common/SpawnMonsterAction.java   [CALLS(first)]
//!
//! The monster object is built by the caller (Java's `new X(…)` argument) and waits outside the
//! room's list, in [`MonsterGroup::pending`](crate::monsters::MonsterGroup::pending), until the
//! first `update()` adds it. The canonical dump refers to it as `s<k>` until then
//! (canonical_state.md §13). A minion spawn builds `new MinionPower(m)`, which core code may not
//! name (the leaf-reference lint): the spawner passes the constructor as a [`PowerCtor`] in
//! place of Java's `isMinion` flag (docs/PORTING.md; Bronze Automaton, The Collector).

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{MonRef, abstract_monster};
use crate::powers::PowerCtor;
use crate::relics;

/// `DURATION` (:14), the constructor's duration.
const DURATION: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct SpawnMonsterAction {
    pub base: ActionBase,
    pub used: bool,
    pub m: MonRef,
    /// `minion` (Java's `isMinion`) is `minion.is_some()`; the value is `new MinionPower(m)`'s
    /// constructor, from the spawner's class (not Java state).
    pub minion: Option<PowerCtor>,
    pub target_slot: i32,
    pub use_smart_positioning: bool,
}

impl SpawnMonsterAction {
    /// `new SpawnMonsterAction(m, isMinion)` (:20-23): `this(m, isMinion, -99)`, then
    /// `useSmartPositioning = true`. `m` must be pending ([`MonsterGroup::detach`](
    /// crate::monsters::MonsterGroup::detach)); `minion` is `None` for `isMinion = false`, else
    /// MinionPower's constructor.
    pub fn new(m: MonRef, minion: Option<PowerCtor>) -> Self {
        let mut a = Self::new_slot(m, minion, -99);
        a.use_smart_positioning = true;
        a
    }

    /// `new SpawnMonsterAction(m, isMinion, slot)` (:25-32): `actionType` SPECIAL, duration 0.1;
    /// `setValues` is never called (target and source null, amount 0).
    pub fn new_slot(m: MonRef, minion: Option<PowerCtor>, slot: i32) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Special),
            duration: DURATION,
            ..ActionBase::default()
        };
        SpawnMonsterAction {
            base,
            used: false,
            m,
            minion,
            target_slot: slot,
            use_smart_positioning: false,
        }
    }
}

impl ActionClass for SpawnMonsterAction {
    const CLASS: &'static str = "actions.common.SpawnMonsterAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("used", FieldType::Bool),
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("minion", FieldType::Bool),
        FieldDecl::new("targetSlot", FieldType::Int),
        FieldDecl::new("useSmartPositioning", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:35-74). On the first call: every relic's `onSpawnMonster(m)` (an enhanced-for
    /// over `player.relics`), `m.init()` (its `rollMove`), `m.applyPowers()`, then the insertion:
    /// at `targetSlot`, or with smart positioning at the number of listed monsters whose `drawX`
    /// is smaller than `m`'s (dead and escaping ones included; only an escape animation moves
    /// `drawX` after the constructor, and the oracle asserts that no spawn happens next to an
    /// escaper, O14(c)). `showHealthBar()` is cosmetic; the Lethality and Time Dilation daily
    /// mods are out of scope. A minion gets `ApplyPowerAction(m, m, new MinionPower(m))` at the
    /// top (the three-argument form: stack amount = the power's -1). Then `tickDuration()`
    /// (0.1 - TICK > 0, so a second call finishes).
    fn update(&mut self, g: &mut Game) {
        if !self.used {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_spawn_monster(g, i, self.m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
            abstract_monster::init(g, self.m);
            abstract_monster::apply_powers(g, self.m);
            if !self.use_smart_positioning {
                g.mons.add_monster(self.target_slot, self.m);
            } else {
                let x = g.mons.get(self.m).c.draw_x;
                let mut position = 0;
                for mo in &g.mons.list {
                    if x > mo.c.draw_x {
                        position += 1;
                    }
                }
                g.mons.add_monster(position, self.m);
            }
            if let Some(minion) = self.minion {
                let me = Creature::Monster(self.m);
                let p = minion.call(me, -1);
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
                add_to_top(g, Action::ApplyPower(a));
            }
            self.used = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.used),
            cx.creature(Some(Creature::Monster(self.m))),
            Value::Bool(self.minion.is_some()),
            Value::Int(i64::from(self.target_slot)),
            Value::Bool(self.use_smart_positioning),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/SpawnMonsterAction.java): the fixed-slot constructor and the
    //! first/second calls. Exordium spawns only through smart positioning (the large slimes'
    //! split, pinned in `acid_slime_l`'s tests and by lockstep); the slot form is Act 2-3's.

    use super::*;
    use crate::actions::TICK;
    use crate::generated::ids::{EncounterId, MonsterId, PowerId};
    use crate::monsters::exordium::cultist;
    use crate::powers::Power;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A 3 Cultists combat plus one more Cultist built and detached (pending).
    fn game() -> (Game, MonRef) {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultists3);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let r = cultist::new(&mut g, 500.0, 0.0, false);
        g.mons.detach(r);
        (g, r)
    }

    /// :20-32: SPECIAL, duration 0.1, slot -99 with smart positioning, or the given slot without.
    #[test]
    fn constructors() {
        let a = SpawnMonsterAction::new(MonRef(9), None);
        assert_eq!(
            (a.base.action_type, a.base.duration, a.base.amount),
            (Some(ActionType::Special), 0.1, 0)
        );
        assert_eq!((a.base.target, a.base.source), (None, None));
        assert_eq!(
            (a.used, a.minion, a.target_slot, a.use_smart_positioning),
            (false, None, -99, true)
        );
        let a = SpawnMonsterAction::new_slot(MonRef(9), Some(PowerCtor(minion)), 2);
        assert_eq!(
            (
                a.used,
                a.minion.is_some(),
                a.target_slot,
                a.use_smart_positioning
            ),
            (false, true, 2, false)
        );
    }

    /// :43-45 and MonsterGroup.addMonster (J:monsters/MonsterGroup.java:25-31): the monster goes
    /// in at the slot, a negative one at 0; one `rollMove` (one `aiRng` draw); the first call
    /// leaves the action running (0.1 - TICK > 0) and the second finishes it with no more work.
    #[test]
    fn the_slot_form_inserts_at_the_slot() {
        for (slot, at) in [(1, 1), (-5, 0), (3, 3)] {
            let (mut g, r) = game();
            let counter = g.rng.ai.counter;
            let mut a = SpawnMonsterAction::new_slot(r, None, slot);
            a.update(&mut g);
            assert_eq!(g.mons.position(r), Some(at), "slot {slot}");
            assert!(!g.mons.is_pending(r));
            assert_eq!(g.rng.ai.counter, counter + 1);
            assert_eq!(g.mons.get(r).move_history.len(), 1);
            assert!(a.used && !a.base.is_done);
            assert_eq!(a.base.duration, 0.1 - TICK);
            let before = g.mons.list.clone();
            a.update(&mut g);
            assert!(a.base.is_done);
            assert_eq!(g.mons.list, before);
        }
    }

    /// :46-55: smart positioning counts the listed monsters whose `drawX` is smaller (x = 500
    /// is right of all three Cultists).
    #[test]
    fn smart_positioning_goes_right_of_smaller_draw_x() {
        let (mut g, r) = game();
        let mut a = SpawnMonsterAction::new(r, None);
        a.update(&mut g);
        assert_eq!(g.mons.position(r), Some(3));
        assert_eq!(g.mons.list[3].id, MonsterId::Cultist);
    }

    /// A stand-in for MinionPower's constructor (core code may not name the class).
    fn minion(owner: Creature, _amount: i32) -> Power {
        Power::base(PowerId::Minion, owner)
    }

    /// :66-68: a minion's first call queues `ApplyPowerAction(m, m, new MinionPower(m))` at the
    /// top, after the insertion (target and source the spawn, stack amount the power's -1); a
    /// spawn that is no minion queues nothing.
    #[test]
    fn a_minion_gets_its_power_at_the_top() {
        let (mut g, r) = game();
        g.am.actions.clear();
        g.am.actions.push_back(Action::cosmetic(
            crate::actions::cosmetic::CosmeticClass::Wait,
        ));
        let mut a = SpawnMonsterAction::new_slot(r, Some(PowerCtor(minion)), 0);
        a.update(&mut g);
        assert!(g.error.is_none());
        assert_eq!(g.mons.position(r), Some(0));
        assert_eq!(g.am.actions.len(), 2);
        match &g.am.actions[0] {
            Action::ApplyPower(p) => {
                let me = Some(Creature::Monster(r));
                assert_eq!((p.base.target, p.base.source, p.base.amount), (me, me, -1));
                let pw = &g.powers[p.power_to_apply];
                assert_eq!((pw.id, pw.owner), (PowerId::Minion, Creature::Monster(r)));
            }
            other => panic!("{other:?}"),
        }
        let (mut g, r) = game();
        g.am.actions.clear();
        SpawnMonsterAction::new_slot(r, None, 0).update(&mut g);
        assert!(g.am.actions.is_empty());
    }
}
