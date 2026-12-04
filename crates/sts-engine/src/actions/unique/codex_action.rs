//! Java: com/megacrit/cardcrawl/actions/unique/CodexAction.java   [CALLS(suspend)]
//!
//! Nilry's Codex at the end of the turn: a choice of three distinct random cards of any type from
//! the combat pools (each `makeCopy()` of the pool's instance), skippable, on the card reward
//! screen in its discovery mode (`customCombatOpen`). A stat-equivalent copy of the chosen card
//! is shuffled into the draw pile at a random spot. Unlike DiscoveryAction, it generates only in
//! its first-call branch (:24-26), and every call first ends it once the monsters are basically
//! dead. The pick closes the screen and the next pass's call reads `discoveryCard`
//! (DESIGN §4.10).

use crate::actions::unique::discovery_action::{generate_card_choices, make_choices};
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::{self, CardAt};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::monster_group;
use crate::screens::card_reward_screen;
use crate::vfx::card_manip::show_card_and_add_to_draw_pile_effect;
use crate::vfx::{self};

#[derive(Clone, Debug, PartialEq)]
pub struct CodexAction {
    pub base: ActionBase,
    pub retrieve_card: bool,
}

impl CodexAction {
    /// `new CodexAction()` (:15-18): `actionType = CARD_MANIPULATION`,
    /// `duration = ACTION_DUR_FAST` (`startDuration` stays 0). `numPlaced` is a static nothing
    /// in the game writes or reads.
    pub fn new() -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        CodexAction {
            base,
            retrieve_card: false,
        }
    }
}

impl Default for CodexAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for CodexAction {
    const CLASS: &'static str = "actions.unique.CodexAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("retrieveCard", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-41).
    fn update(&mut self, g: &mut Game) {
        if monster_group::are_monsters_basically_dead(g) {
            self.base.is_done = true;
        } else if self.base.duration == ACTION_DUR_FAST {
            // :25 generateCardChoices() (:43-63), then customCombatOpen(…, TEXT[1], true)
            let Some(ids) = generate_card_choices(g, None) else {
                return;
            };
            let choices = make_choices(g, ids);
            card_reward_screen::custom_combat_open(g, &choices, true);
            self.base.tick_duration();
        } else {
            if !self.retrieve_card {
                if let Some(d) = g.ui.card_reward.discovery_card {
                    // :30-32: `codexCard` is a stat-equivalent copy no pile holds; the six-argument
                    // effect (randomSpot, no card offset, not to the bottom) inserts its own copy
                    // of it at a random spot of the draw pile. `current_x` and the effect's
                    // coordinates are display.
                    let mut codex_card =
                        abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(d));
                    let e = show_card_and_add_to_draw_pile_effect::new(
                        g,
                        &mut codex_card,
                        true,
                        false,
                        false,
                    );
                    vfx::add_to_effect_list(g, e);
                    g.ui.card_reward.discovery_card = None;
                }
                self.retrieve_card = true;
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.retrieve_card)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/CodexAction.java:22-23): every call first ends the action once
    //! the monsters are basically dead, before any generation or screen.

    use super::*;
    use crate::actions::ActionClass;
    use crate::generated::enums::CurrentScreen;
    use crate::generated::ids::EncounterId;
    use crate::rng::Stream;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn basically_dead_monsters_end_it_at_once() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        for m in &mut g.mons.list {
            m.c.is_dying = true;
        }
        let before = *g.rng.get(Stream::CardRandomRng);
        let mut a = CodexAction::new();
        a.update(&mut g);
        assert!(a.base().is_done);
        assert_eq!(g.ui.screen, CurrentScreen::None);
        assert!(!g.ui.is_screen_up);
        assert_eq!(*g.rng.get(Stream::CardRandomRng), before);
    }
}
