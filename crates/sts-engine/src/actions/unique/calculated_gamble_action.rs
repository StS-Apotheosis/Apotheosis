//! Java: com/megacrit/cardcrawl/actions/unique/CalculatedGambleAction.java   [CALLS(single)]

use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `CalculatedGambleAction` (a leaf action: `Action::CalculatedGamble`).
#[derive(Clone, Debug, PartialEq)]
pub struct CalculatedGambleAction {
    pub base: ActionBase,
    /// `float startingDuration` (:10).
    pub starting_duration: f32,
    /// `boolean isUpgraded` (:11).
    pub is_upgraded: bool,
}

impl CalculatedGambleAction {
    /// `new CalculatedGambleAction(upgraded)` (:13-19): the target is the player, WAIT, both
    /// durations `Settings.ACTION_DUR_FAST`.
    pub fn new(upgraded: bool) -> Self {
        let base = ActionBase {
            target: Some(Creature::Player),
            action_type: Some(ActionType::Wait),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        CalculatedGambleAction {
            base,
            starting_duration: ACTION_DUR_FAST,
            is_upgraded: upgraded,
        }
    }
}

impl LeafActionClass for CalculatedGambleAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for CalculatedGambleAction {
    const CLASS: &'static str = "actions.unique.CalculatedGambleAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 62 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("startingDuration", FieldType::Float),
        FieldDecl::new("isUpgraded", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:22-35).
    fn update(&mut self, g: &mut Game) {
        // :23
        if self.base.duration == self.starting_duration {
            // :24
            let count = g.player.hand.len() as i32;
            let target = self.base.target;
            if self.is_upgraded {
                // :26-27: the discard lands on top of the draw.
                let a = DrawCardAction::new(g, target, count + 1, false);
                add_to_top(g, Action::DrawCard(a));
                let d = DiscardAction::new(Creature::Player, target, count, true, false);
                add_to_top(g, Action::Discard(d));
            } else if count != 0 {
                // :29-30
                let a = DrawCardAction::new(g, target, count, false);
                add_to_top(g, Action::DrawCard(a));
                let d = DiscardAction::new(Creature::Player, target, count, true, false);
                add_to_top(g, Action::Discard(d));
            }
            // :33
            self.base.is_done = true;
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::f32(self.starting_duration),
            Value::Bool(self.is_upgraded),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/CalculatedGambleAction.java:25-27): the upgraded branch.
    //! `CalculatedGamble.use` always passes `false` (J:cards/green/CalculatedGamble.java:31), so
    //! no lockstep combat reaches it.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g
    }

    fn queued(g: &Game) -> Vec<&'static str> {
        g.am.actions
            .iter()
            .map(|a| a.class().rsplit('.').next().unwrap())
            .collect()
    }

    /// Upgraded: draws one more than the hand held, and the discard sits above the draw; an
    /// empty hand still draws one.
    #[test]
    fn the_upgraded_form_draws_one_more_and_acts_on_an_empty_hand() {
        let mut g = game();
        let count = g.player.hand.len() as i32;
        let mut act = CalculatedGambleAction::new(true);
        act.update(&mut g);
        assert!(act.base.is_done);
        assert_eq!(queued(&g), ["DiscardAction", "DrawCardAction"]);
        let Some(Action::DrawCard(d)) = g.am.actions.back() else {
            panic!("the draw is below the discard")
        };
        assert_eq!(d.base.amount, count + 1);

        g.am.actions.clear();
        g.player.hand.clear();
        let mut act = CalculatedGambleAction::new(true);
        act.update(&mut g);
        assert_eq!(queued(&g), ["DiscardAction", "DrawCardAction"]);

        // Not upgraded, nothing in hand: nothing queued.
        g.am.actions.clear();
        let mut act = CalculatedGambleAction::new(false);
        act.update(&mut g);
        assert!(act.base.is_done);
        assert!(queued(&g).is_empty());
    }
}
