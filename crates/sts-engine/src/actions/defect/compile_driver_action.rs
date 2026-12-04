//! Java: com/megacrit/cardcrawl/actions/defect/CompileDriverAction.java   [CALLS(single)]

use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::OrbId;

/// `CompileDriverAction` (a leaf action: `Action::CompileDriver`).
#[derive(Clone, Debug, PartialEq)]
pub struct CompileDriverAction {
    pub base: ActionBase,
}

impl CompileDriverAction {
    /// `new CompileDriverAction(source, amount)` (:11-14).
    pub fn new(source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        // `setValues(this.target, source, amount)`: `target` is still null.
        base.set_values(None, source, amount);
        base.action_type = Some(ActionType::Wait);
        CompileDriverAction { base }
    }
}

impl LeafActionClass for CompileDriverAction {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;
}

impl ActionClass for CompileDriverAction {
    const CLASS: &'static str = "actions.defect.CompileDriverAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 61 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-32).
    fn update(&mut self, g: &mut Game) {
        // `orbList`: the distinct orb ids that are neither null nor "Empty" (an empty slot's
        // class is the state, `Orb::id`), as a count of the classes seen.
        let mut seen = [false; OrbId::COUNT];
        let mut distinct = 0i32;
        for o in g.player.orbs.as_slice() {
            if !o.is_empty_slot() && !seen[o.id.index()] {
                seen[o.id.index()] = true;
                distinct += 1;
            }
        }
        let to_draw = distinct.wrapping_mul(self.base.amount);
        if to_draw > 0 {
            let a = DrawCardAction::new(g, self.base.source, to_draw, false);
            add_to_top(g, Action::DrawCard(a));
        }
        self.base.is_done = true;
    }
}
