//! Java: com/megacrit/cardcrawl/actions/utility/LoseBlockAction.java   [CALLS(first)]
//!
//! Its only in-scope caller is The Guardian (a boss, J:monsters/exordium/TheGuardian.java);
//! until that class is ported, the unit tests below pin it.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature};
use crate::game::Game;

/// The first-call guard's literal 0.5F (:14), the duration `setValues` sets.
const DURATION: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub struct LoseBlockAction {
    pub base: ActionBase,
}

impl LoseBlockAction {
    /// `new LoseBlockAction(target, source, amount)` (:7-10): `setValues(target, source,
    /// amount)` (duration 0.5), `actionType` BLOCK.
    pub fn new(target: Creature, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(target), source, amount);
        base.action_type = Some(ActionType::Block);
        LoseBlockAction { base }
    }
}

impl ActionClass for LoseBlockAction {
    const CLASS: &'static str = "actions.utility.LoseBlockAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:12-24): on the first call, done at once (no tick) when the target has no
    /// block, else `target.loseBlock(amount)`; then `tickDuration()`.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION {
            let t = self
                .base
                .target
                .expect("LoseBlockAction dereferences its target");
            if g.core(t).block == 0 {
                self.base.is_done = true;
                return;
            }
            creature::lose_block(g, t, self.base.amount, false);
        }
        self.base.tick_duration();
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/utility/LoseBlockAction.java): The Guardian, its only in-scope user,
    //! is not ported yet, so lockstep cannot reach it.

    use super::*;
    use crate::actions::TICK;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        start_combat(&spec, TraceOpts::NONE).unwrap()
    }

    /// :7-10: `setValues` (duration 0.5, target, source, amount) and `actionType` BLOCK.
    #[test]
    fn constructor() {
        let g = game();
        let m = Creature::Monster(g.mons.list[0].r);
        let a = LoseBlockAction::new(m, Some(m), 7);
        assert_eq!(
            (a.base.target, a.base.source, a.base.amount),
            (Some(m), Some(m), 7)
        );
        assert_eq!(a.base.duration, 0.5);
        assert_eq!(a.base.start_duration, 0.0);
        assert_eq!(a.base.action_type, Some(ActionType::Block));
    }

    /// :14-23: with block, the first call removes `amount` of it (floored at 0) and ticks; later
    /// calls only tick until the duration runs out.
    #[test]
    fn loses_block_on_the_first_call_only() {
        let mut g = game();
        let m = Creature::Monster(g.mons.list[0].r);
        g.core_mut(m).block = 10;
        let mut a = LoseBlockAction::new(m, Some(m), 4);
        a.update(&mut g);
        assert_eq!(g.core(m).block, 6);
        assert_eq!(a.base.duration, 0.5 - TICK);
        assert!(!a.base.is_done);
        a.update(&mut g);
        assert_eq!(g.core(m).block, 6);
        let mut a = LoseBlockAction::new(m, Some(m), 9);
        a.update(&mut g);
        assert_eq!(g.core(m).block, 0);
    }

    /// :15-18: no block: done on the first call, with no tick.
    #[test]
    fn no_block_finishes_at_once() {
        let mut g = game();
        let m = Creature::Monster(g.mons.list[0].r);
        g.core_mut(m).block = 0;
        let mut a = LoseBlockAction::new(m, Some(m), 4);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(a.base.duration, 0.5);
    }
}
