//! Java: com/megacrit/cardcrawl/actions/unique/DoubleYourBlockAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature};
use crate::game::Game;

/// The constructor's and `update`'s literal 0.5F (:10, :17).
const DURATION: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub struct DoubleYourBlockAction {
    pub base: ActionBase,
}

impl DoubleYourBlockAction {
    /// `new DoubleYourBlockAction(target)` (:9-13): no `setValues`.
    pub fn new(target: Option<Creature>) -> Self {
        let base = ActionBase {
            duration: DURATION,
            action_type: Some(ActionType::Block),
            target,
            ..ActionBase::default()
        };
        DoubleYourBlockAction { base }
    }
}

impl ActionClass for DoubleYourBlockAction {
    const CLASS: &'static str = "actions.unique.DoubleYourBlockAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-23): `addBlock(currentBlock)` through the block hooks (Frail does not
    /// apply: `addBlock` is not the card's block calculation).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION
            && let Some(t) = self.base.target
            && g.core(t).block > 0
        {
            // FlashAtkImgEffect(SHIELD): cosmetic
            let b = g.core(t).block;
            creature::add_block(g, t, b);
        }
        self.base.tick_duration();
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/DoubleYourBlockAction.java:15-23; its one Ironclad user,
    //! Entrench, is another track's): the first call adds the current block once, later calls
    //! and a target without block change nothing.

    use super::*;
    use crate::actions::Action;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn first_call_adds_the_current_block_once() {
        for start in [0, 7] {
            let mut g = start_combat(
                &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
                TraceOpts::NONE,
            )
            .unwrap();
            g.player.c.block = start;
            let mut a = Action::DoubleYourBlock(DoubleYourBlockAction::new(Some(Creature::Player)));
            a.update(&mut g);
            // addBlock with no block hooks in play: currentBlock + currentBlock.
            assert_eq!(g.player.c.block, start + start);
            let mut calls = 1;
            while !a.is_done() {
                a.update(&mut g);
                calls += 1;
            }
            assert_eq!(g.player.c.block, start + start, "only the first call acts");
            // 0.5F in TICK steps: 0.4, 0.3, 0.2, 0.1, ~0, then negative.
            assert!(calls > 1);
        }
    }
}
