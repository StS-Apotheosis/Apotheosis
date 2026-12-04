//! Java: com/megacrit/cardcrawl/actions/utility/ChooseOneColorless.java   [CALLS(suspend)]
//!
//! Toolbox's battle-start choice (queued by `relics::toolbox`'s `atBattleStartPreDraw`; ported
//! with track X and pinned by `tests/it/m3_colorless.rs`): three distinct random colorless
//! cards on the card reward screen in its discovery mode, not skippable; a stat-equivalent copy
//! of the pick into the hand (or the discard pile past ten cards). Unlike DiscoveryAction it
//! generates only on its first call.

use crate::actions::unique::discovery_action::{generate_colorless_card_choices, make_choices};
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::card_reward_screen;
use crate::vfx::card_manip::{
    has_master_reality_power, show_card_and_add_to_discard_effect, show_card_and_add_to_hand_effect,
};
use crate::vfx::{self};

/// The hand size the retrieval compares with (the literal 10, :36, :41).
const HAND_LIMIT: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct ChooseOneColorless {
    pub base: ActionBase,
    pub retrieve_card: bool,
}

impl ChooseOneColorless {
    /// `new ChooseOneColorless()` (:15-19): CARD_MANIPULATION, `ACTION_DUR_FAST`, `amount` 1.
    pub fn new() -> Self {
        ChooseOneColorless {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                amount: 1,
                ..ActionBase::default()
            },
            retrieve_card: false,
        }
    }

    /// The retrieval of the chosen card `d` (:28-52): a stat-equivalent copy (upgraded under
    /// MasterRealityPower), placed by `amount` and the hand size through a
    /// `ShowCardAndAddToHandEffect` (CTOR: into the hand now) or a three-argument
    /// `ShowCardAndAddToDiscardEffect` (DEFERRED: the copy onto the discard pile now). The screen
    /// positions are display.
    fn retrieve(&self, g: &mut Game, d: CardRef) {
        let mut dis_card = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(d));
        if has_master_reality_power(g) {
            // :30-32 disCard.upgrade()
            abstract_card::upgrade_in(g, CardAt::Value(&mut dis_card));
        }
        let c = g.cards.push(dis_card);
        let hand = g.player.hand.len();
        if self.base.amount == 1 {
            if hand < HAND_LIMIT {
                show_card_and_add_to_hand_effect::new(g, c);
            } else {
                let e = show_card_and_add_to_discard_effect::new_copy(g, c);
                vfx::add_to_effect_list(g, e);
            }
        } else if (hand as i32).wrapping_add(self.base.amount) <= HAND_LIMIT as i32 || hand == 9 {
            // :41-46 (`hand.size() + this.amount <= 10`, then `hand.size() == 9`): the hand.
            show_card_and_add_to_hand_effect::new(g, c);
        } else {
            // :47-50
            let e = show_card_and_add_to_discard_effect::new_copy(g, c);
            vfx::add_to_effect_list(g, e);
        }
    }
}

impl Default for ChooseOneColorless {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for ChooseOneColorless {
    const CLASS: &'static str = "actions.utility.ChooseOneColorless";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("retrieveCard", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-60).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // :24 `customCombatOpen(generateCardChoices(), CardRewardScreen.TEXT[1], false)`.
            let Some(ids) = generate_colorless_card_choices(g) else {
                return;
            };
            let choices = make_choices(g, ids);
            card_reward_screen::custom_combat_open(g, &choices, false);
            self.base.tick_duration();
        } else {
            if !self.retrieve_card {
                if let Some(d) = g.ui.card_reward.discovery_card {
                    self.retrieve(g, d);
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
