//! Java: com/megacrit/cardcrawl/actions/defect/TriggerEndOfTurnOrbsAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::orbs;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TriggerEndOfTurnOrbsAction {
    pub base: ActionBase,
}

impl TriggerEndOfTurnOrbsAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for TriggerEndOfTurnOrbsAction {
    const CLASS: &'static str = "actions.defect.TriggerEndOfTurnOrbsAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:11-23): each orb's `onEndOfTurn()` in slot order, then Gold-Plated Cables'
    /// second call on the first orb (`hasRelic("Cables")`, read by id, and slot 0 not an
    /// `EmptyOrbSlot`). A player without orb slots (every class but the Defect) runs only
    /// `isDone`.
    fn update(&mut self, g: &mut Game) {
        if !g.player.orbs.is_empty() {
            // An enhanced-for over `player.orbs` (:13-15); no `onEndOfTurn` changes the list.
            let mut i = 0;
            while i < g.player.orbs.len() {
                let cme_len = g.player.orbs.len();
                orbs::on_end_of_turn(g, i);
                i += 1;
                crate::cme_guard!(cme_len, g.player.orbs.len(), i);
            }
            if abstract_player::has_relic(g, RelicId::Cables)
                && !g.player.orbs.as_slice()[0].is_empty_slot()
            {
                orbs::on_end_of_turn(g, 0);
            }
        }
        self.base.is_done = true;
    }
}
