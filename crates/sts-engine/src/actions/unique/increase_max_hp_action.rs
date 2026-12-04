//! Java: com/megacrit/cardcrawl/actions/unique/IncreaseMaxHpAction.java   [CALLS(first)]
//!
//! Its one caller is the burning elite's buff (`MonsterRoomElite.applyEmeraldEliteBuff` case 1,
//! J:rooms/MonsterRoomElite.java:39-41: `new IncreaseMaxHpAction(m, 0.25F, true)` per monster),
//! behind the final act.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::monsters::MonRef;
use crate::num::jround;

#[derive(Clone, Debug, PartialEq)]
pub struct IncreaseMaxHpAction {
    pub base: ActionBase,
    /// `showEffect` (:9).
    pub show_effect: bool,
    /// `increasePercent` (:10).
    pub increase_percent: f32,
}

impl IncreaseMaxHpAction {
    /// `new IncreaseMaxHpAction(m, increasePercent, showEffect)` (:12-23): `startDuration =
    /// ACTION_DUR_XFAST` (FAST_MODE, the only branch: DESIGN §9.1 O7), `duration =
    /// startDuration`, the target `m`.
    pub fn new(m: MonRef, increase_percent: f32, show_effect: bool) -> Self {
        let base = ActionBase {
            start_duration: ACTION_DUR_XFAST,
            duration: ACTION_DUR_XFAST,
            target: Some(Creature::Monster(m)),
            ..ActionBase::default()
        };
        IncreaseMaxHpAction {
            base,
            show_effect,
            increase_percent,
        }
    }
}

impl ActionClass for IncreaseMaxHpAction {
    const CLASS: &'static str = "actions.unique.IncreaseMaxHpAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("showEffect", FieldType::Bool),
        FieldDecl::new("increasePercent", FieldType::Float),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-32): on the first call `target.increaseMaxHp(MathUtils.round(
    /// target.maxHealth * increasePercent), showEffect)` (javap: `i2f; fmul;
    /// MathUtils.round(F)I`), then `tickDuration()`.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            let t = self.base.target.expect("IncreaseMaxHpAction has a target");
            let amount = jround(g.core(t).max_hp as f32 * self.increase_percent);
            creature::increase_max_hp(g, t, amount, self.show_effect);
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.show_effect),
            Value::f32(self.increase_percent),
        ]
    }
}
