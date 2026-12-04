//! Java: com/megacrit/cardcrawl/actions/ClearCardQueueAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;
use crate::vfx::{self, Effect};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ClearCardQueueAction {
    pub base: ActionBase,
}

impl ClearCardQueueAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for ClearCardQueueAction {
    const CLASS: &'static str = "actions.ClearCardQueueAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()`: every queued card still in limbo gets an `ExhaustCardEffect` and leaves limbo;
    /// then the queue is cleared.
    fn update(&mut self, g: &mut Game) {
        // A for-each over the queue: the body changes only limbo and the effect list.
        let mut qi = 0;
        while qi < g.am.card_queue.len() {
            let item = g.am.card_queue[qi];
            qi += 1;
            if let Some(c) = item.card
                && let Some(i) = g.player.limbo.iter().position(|&x| x == c)
            {
                vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
                g.player.limbo.remove(i);
            }
        }
        g.am.card_queue.clear();
        self.base.is_done = true;
    }
}
