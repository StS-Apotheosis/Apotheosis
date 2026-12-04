//! Java: com/megacrit/cardcrawl/actions/unique/SummonGremlinAction.java   [CALLS(multi)]
//!
//! Gremlin Leader's Rally. The constructor (run in the leader's `takeTurn`) picks the slot, draws
//! and builds the gremlin, writes it into the leader's `gremlins` array (Java passes the array
//! itself) and calls every relic's `onSpawnMonster`; the gremlin then waits outside the room's
//! list in [`MonsterGroup::pending`](crate::monsters::MonsterGroup::pending) until the first
//! `update()` adds it (the canonical dump refers to it as `s<k>`, canonical_state.md §13). The
//! last call runs its `usePreBattleAction`. Core code may not name the leader's class (the
//! leaf-reference lint), so the leader passes its array's accessor ([`GremlinSlots`]) and
//! MinionPower's constructor ([`PowerCtor`]).

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::MonsterId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::helpers::monster_helper;
use crate::monsters::{self, MonRef, abstract_monster};
use crate::powers::PowerCtor;
use crate::relics;
use crate::{rng, site};

/// The leader's `gremlins` array (`AbstractMonster[3]`, J:monsters/city/GremlinLeader.java:36),
/// as the constructor's argument: the leader and the accessor of its field.
#[derive(Clone, Copy)]
pub struct GremlinSlots {
    pub leader: MonRef,
    pub get: fn(&mut Game, MonRef) -> &mut [Option<MonRef>; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct SummonGremlinAction {
    pub base: ActionBase,
    /// `m`: the summoned gremlin; null only when no slot was free (never in the game: Rally is
    /// chosen with at most one gremlin alive and summons two).
    pub m: Option<MonRef>,
    /// Not Java state: `new MinionPower(m)` (:118), from the leader's class.
    pub minion: PowerCtor,
}

impl SummonGremlinAction {
    /// `new SummonGremlinAction(gremlins)` (:24-44): SPECIAL, `startDuration` and `duration`
    /// `ACTION_DUR_FAST` (FAST_MODE); `setValues` is never called. Then `identifySlot`; with a
    /// slot, `getRandomGremlin(slot)` (one `aiRng` draw and the gremlin's constructor), the
    /// array's write, and every relic's `onSpawnMonster(m)` (an enhanced-for over
    /// `player.relics`). With none, the log line (logging) and `m` stays null.
    pub fn new(g: &mut Game, gremlins: GremlinSlots, minion: PowerCtor) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Special),
            start_duration: ACTION_DUR_FAST,
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        let mut a = SummonGremlinAction {
            base,
            m: None,
            minion,
        };
        let slot = identify_slot(g, gremlins);
        if slot != -1 {
            let m = get_random_gremlin(g, slot);
            a.m = Some(m);
            (gremlins.get)(g, gremlins.leader)[slot as usize] = Some(m);
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_spawn_monster(g, i, m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        a
    }
}

/// `identifySlot(gremlins)` (:46-54): the first slot that is null or holds a dying monster, or
/// -1.
fn identify_slot(g: &mut Game, gremlins: GremlinSlots) -> i32 {
    let slots = *(gremlins.get)(g, gremlins.leader);
    for (i, s) in slots.iter().enumerate() {
        match *s {
            None => return i as i32,
            Some(m) if g.mons.get(m).c.is_dying => return i as i32,
            Some(_) => {}
        }
    }
    -1
}

/// `getRandomGremlin(slot)` (:56-87): the pool `[Warrior ×2, Thief ×2, Fat ×2, Tsundere,
/// Wizard]`, the slot's position (`GremlinLeader.POSX/POSY`; slot 0's for any other), then
/// `MonsterHelper.getGremlin(pool.get(aiRng.random(0, size - 1)), x, y)`. The new gremlin is
/// pending: Java builds it outside the room's list.
fn get_random_gremlin(g: &mut Game, slot: i32) -> MonRef {
    const POOL: [MonsterId; 8] = [
        MonsterId::GremlinWarrior,
        MonsterId::GremlinWarrior,
        MonsterId::GremlinThief,
        MonsterId::GremlinThief,
        MonsterId::GremlinFat,
        MonsterId::GremlinFat,
        MonsterId::GremlinTsundere,
        MonsterId::GremlinWizard,
    ];
    let (x, y) = monster_helper::gremlin_leader_pos(if (0..3).contains(&slot) {
        slot as usize
    } else {
        0
    });
    let k = rng!(
        g,
        AiRng.random_range(0, POOL.len() as i32 - 1),
        site!("SummonGremlinAction#getRandomGremlin")
    );
    let m = monster_helper::get_gremlin(g, POOL[k as usize], x, y);
    g.mons.detach(m);
    m
}

/// `getSmartPosition()` (:89-101): the number of leading list monsters whose `drawX` is smaller
/// than the gremlin's, stopping at the first that is not (dead and escaped ones included; an
/// escaper's `drawX` drifts in Java, but the gremlins escape only once the leader is dead, after
/// which nothing summons).
fn get_smart_position(g: &Game, m: MonRef) -> i32 {
    let x = g.mons.get(m).c.draw_x;
    let mut position = 0;
    for mo in &g.mons.list {
        // `if (!(this.m.drawX > mo.drawX)) break;` (an unordered compare breaks too)
        if x.partial_cmp(&mo.c.draw_x) != Some(std::cmp::Ordering::Greater) {
            break;
        }
        position += 1;
    }
    position
}

impl ActionClass for SummonGremlinAction {
    const CLASS: &'static str = "actions.unique.SummonGremlinAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("m", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:103-129). The first call (`duration == startDuration`): `m.init()` (its
    /// `rollMove`), `m.applyPowers()`, the insertion at `getSmartPosition()`, then
    /// `ApplyPowerAction(m, m, new MinionPower(m))` at the bottom (the three-argument form: stack
    /// amount = the power's amount). `animX` and `showHealthBar()` are render; the Lethality and
    /// Time Dilation daily mods are out of scope. Every call ticks; the call that finishes runs
    /// `m.usePreBattleAction()` (0.25 → 0.15 → 0.05 → done: the third call).
    fn update(&mut self, g: &mut Game) {
        // Java dereferences `m` at once: a null `m` throws (unreachable, see the field).
        let m = self
            .m
            .expect("SummonGremlinAction.update with no gremlin (Java: NullPointerException)");
        let me = Creature::Monster(m);
        if self.base.duration == self.base.start_duration {
            abstract_monster::init(g, m);
            abstract_monster::apply_powers(g, m);
            let position = get_smart_position(g, m);
            g.mons.add_monster(position, m);
            let p = self.minion.call(me, -1);
            let stack = p.amount;
            let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
            add_to_bottom(g, Action::ApplyPower(a));
        }
        self.base.tick_duration();
        if self.base.is_done {
            monsters::use_pre_battle_action(g, m);
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.m.map(Creature::Monster))]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/SummonGremlinAction.java): the slot choice (:46-54), the
    //! smart position's scan (:89-101) and the three calls of `update()` (:103-129).

    use super::*;
    use crate::actions::TICK;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::generated::ui_consts::{WIDTH, X_SCALE};
    use crate::monsters::city::gremlin_leader::{self, GremlinLeader};
    use crate::powers::minion_power;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn slots(g: &mut Game, m: MonRef) -> &mut [Option<MonRef>; 3] {
        &mut GremlinLeader::f_mut(g, m).gremlins
    }

    fn minion() -> PowerCtor {
        PowerCtor(|owner, _| minion_power::new(owner))
    }

    /// A Gremlin Leader combat at its first decision: the slots are the two gremlins and null.
    fn leader() -> (Game, MonRef, GremlinSlots) {
        let spec = CombatSpec::ironclad_starter(11, EncounterId::GremlinLeader);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let m = g.mons.list[2].r;
        (
            g,
            m,
            GremlinSlots {
                leader: m,
                get: slots,
            },
        )
    }

    /// :46-54: the first slot that is null or holds a dying monster; -1 when all three hold
    /// living monsters, and then the constructor draws nothing and leaves `m` null (:34-36).
    #[test]
    fn identify_slot_takes_the_first_null_or_dying_slot() {
        let (mut g, m, s) = leader();
        assert_eq!(identify_slot(&mut g, s), 2);
        g.mons.list[1].c.is_dying = true;
        assert_eq!(identify_slot(&mut g, s), 1);
        g.mons.list[0].c.is_dying = true;
        assert_eq!(identify_slot(&mut g, s), 0);
        g.mons.list[0].c.is_dying = false;
        g.mons.list[1].c.is_dying = false;
        slots(&mut g, m)[2] = Some(m);
        assert_eq!(identify_slot(&mut g, s), -1);
        let counter = g.rng.ai.counter;
        let a = SummonGremlinAction::new(&mut g, s, minion());
        assert_eq!((a.m, g.rng.ai.counter), (None, counter));
    }

    /// :33-43, :56-87: a dying slot is reused. The new gremlin (one `aiRng` draw) is built at that
    /// slot's position, pending (outside the list), and written into the slot; the dead one stays
    /// listed.
    #[test]
    fn a_dying_slot_is_refilled() {
        let (mut g, m, s) = leader();
        let dead = g.mons.list[0].r;
        g.mons.list[0].c.is_dying = true;
        g.mons.list[0].c.is_dead = true;
        let counter = g.rng.ai.counter;
        let a = SummonGremlinAction::new(&mut g, s, minion());
        let r = a.m.unwrap();
        assert_eq!(g.rng.ai.counter, counter + 1);
        assert_eq!(slots(&mut g, m)[0], Some(r));
        assert!(g.mons.is_pending(r) && g.mons.position(dead) == Some(0));
        let mo = g.mons.get(r);
        // GremlinWizard's constructor passes `x - 35.0F` (J:monsters/exordium/GremlinWizard.java:38).
        let shift = if mo.id == crate::generated::ids::MonsterId::GremlinWizard {
            35.0
        } else {
            0.0
        };
        let x = gremlin_leader::POSX[0] - shift;
        assert_eq!(mo.c.draw_x, WIDTH as f32 * 0.75 + x * X_SCALE);
    }

    /// :89-101: the scan counts the leading monsters left of the gremlin and stops at the first
    /// that is not: an equal `drawX` (the dead gremlin of the same slot) stops it, so the new one
    /// goes in front of it; and a monster further right stops it even if one after it is left of
    /// the gremlin (SpawnMonsterAction counts every one instead).
    #[test]
    fn smart_position_stops_at_the_first_monster_not_left_of_it() {
        let (mut g, _m, s) = leader();
        g.mons.list[0].c.is_dying = true;
        g.mons.list[0].c.is_dead = true;
        let r = SummonGremlinAction::new(&mut g, s, minion()).m.unwrap();
        let x = g.mons.get(r).c.draw_x;
        g.mons.list[0].c.draw_x = x;
        assert_eq!(get_smart_position(&g, r), 0);
        g.mons.list[0].c.draw_x = x - 1.0;
        assert_eq!(get_smart_position(&g, r), 1);
        g.mons.list[1].c.draw_x = x + 1.0;
        g.mons.list[2].c.draw_x = x - 1.0;
        assert_eq!(get_smart_position(&g, r), 1);
    }

    /// :103-129 at `TICK` (0.25 → 0.15 → 0.05 → done): the first call rolls the gremlin's move,
    /// inserts it and queues its MinionPower at the bottom; the third finishes and runs its
    /// `usePreBattleAction`.
    #[test]
    fn three_calls_insert_then_finish() {
        let (mut g, _m, s) = leader();
        g.mons.list[1].c.is_dying = true;
        g.mons.list[1].c.is_dead = true;
        let mut a = SummonGremlinAction::new(&mut g, s, minion());
        let r = a.m.unwrap();
        let queued = g.am.actions.len();
        a.update(&mut g);
        assert!(!g.mons.is_pending(r) && g.mons.get(r).move_.is_some());
        assert_eq!(g.am.actions.len(), queued + 1);
        match g.am.actions.back() {
            Some(Action::ApplyPower(p)) => {
                assert_eq!(p.base.target, Some(Creature::Monster(r)));
                assert_eq!(g.powers[p.power_to_apply].id, PowerId::Minion);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(a.base.duration, ACTION_DUR_FAST - TICK);
        a.update(&mut g);
        assert!(!a.base.is_done);
        a.update(&mut g);
        assert!(a.base.is_done);
    }
}
