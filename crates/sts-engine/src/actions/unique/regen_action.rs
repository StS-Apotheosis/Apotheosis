//! Java: com/megacrit/cardcrawl/actions/unique/RegenAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature, get_power};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct RegenAction {
    pub base: ActionBase,
}

impl RegenAction {
    /// `new RegenAction(target, amount)` (:12-17): no `setValues`, so `source` stays null.
    pub fn new(target: Option<Creature>, amount: i32) -> Self {
        let base = ActionBase {
            target,
            amount,
            action_type: Some(ActionType::Damage),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        RegenAction { base }
    }
}

impl ActionClass for RegenAction {
    const CLASS: &'static str = "actions.unique.RegenAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-45).
    fn update(&mut self, g: &mut Game) {
        if g.room.phase != RoomPhase::Combat {
            self.base.is_done = true;
        } else {
            if self.base.duration == ACTION_DUR_FAST {
                let t = self
                    .base
                    .target
                    .expect("RegenAction dereferences its target");
                if g.core(t).hp > 0 {
                    // tint: display
                    // `target.heal(amount, true)`: AbstractCreature's (no class overrides the
                    // two-argument heal).
                    creature::heal(g, t, self.base.amount, true);
                }
                if g.core(t).is_player
                    && let Some(p) = get_power(g, t, PowerId::Regeneration)
                {
                    g.powers[p].amount -= 1;
                    if g.powers[p].amount == 0 {
                        // `target.powers.remove(p)`: the list removal alone (no onRemove, no
                        // onModifyPower).
                        let list = &mut g.core_mut(t).powers;
                        if let Some(i) = list.iter().position(|&x| x == p) {
                            list.remove(i);
                        }
                    }
                    // else updateDescription: text
                }
            }
            self.base.tick_duration();
        }
    }
}
