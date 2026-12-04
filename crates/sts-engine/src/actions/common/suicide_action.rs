//! Java: com/megacrit/cardcrawl/actions/common/SuicideAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{MonRef, abstract_monster};

#[derive(Clone, Debug, PartialEq)]
pub struct SuicideAction {
    pub base: ActionBase,
    pub m: MonRef,
    pub relic_trigger: bool,
}

impl SuicideAction {
    /// `new SuicideAction(target, triggerRelics)` (:14-19); `new SuicideAction(target)` (:10-12)
    /// passes `true`. `setValues` is never called: target and source stay null, amount 0; the
    /// duration is 0 and `actionType` DAMAGE.
    pub fn new(target: MonRef, trigger_relics: bool) -> Self {
        let base = ActionBase {
            duration: 0.0,
            action_type: Some(ActionType::Damage),
            ..ActionBase::default()
        };
        SuicideAction {
            base,
            m: target,
            relic_trigger: trigger_relics,
        }
    }
}

impl ActionClass for SuicideAction {
    const CLASS: &'static str = "actions.common.SuicideAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("relicTrigger", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-31): on the first call the monster's `gold` and `currentHealth` go to 0 and
    /// `die(relicTrigger)` runs, the base `die(boolean)` (no Exordium class overrides it; the
    /// no-argument `die()` the classes override is not called); `healthBarUpdatedEvent()` is
    /// cosmetic. Then `tickDuration()`, which finishes it (0 - TICK < 0). Not Java: the HP the
    /// action takes from a monster not yet dying is recorded in its public `know.suicide_hp`
    /// (`MonsterKnow`, never read by game logic) for the env's progress measures.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == 0.0 {
            let mo = g.mons.get_mut(self.m);
            if !mo.c.is_dying {
                mo.know.suicide_hp = mo.c.hp;
            }
            let c = &mut mo.c;
            c.gold = 0;
            c.hp = 0;
            abstract_monster::die(g, self.m, self.relic_trigger);
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(Creature::Monster(self.m))),
            Value::Bool(self.relic_trigger),
        ]
    }
}
