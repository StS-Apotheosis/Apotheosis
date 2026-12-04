//! Java: com/megacrit/cardcrawl/actions/unique/MadnessAction.java   [CALLS(first)]
//!
//! Madness: a random hand card costs 0 for the rest of the combat. A card costing more than 0
//! this turn is preferred (`betterPossible`): the draws on `cardRandomRng` repeat (Java recurses)
//! until they hit one; otherwise a card whose base cost is more than 0.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::{rng, site};

#[derive(Clone, Debug, PartialEq)]
pub struct MadnessAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
}

impl MadnessAction {
    /// `new MadnessAction()` (:13-17): CARD_MANIPULATION, `ACTION_DUR_FAST`.
    pub fn new() -> Self {
        MadnessAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            p: Creature::Player,
        }
    }
}

impl Default for MadnessAction {
    fn default() -> Self {
        Self::new()
    }
}

/// `hand.getRandomCard(cardRandomRng)` (J:cards/CardGroup.java:553-555).
fn random_hand_card(g: &mut Game) -> CardRef {
    let n = g.player.hand.len() as i32;
    let i = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("CardGroup#getRandomCard")
    );
    g.player.hand[i as usize]
}

/// `findAndModifyCard(better)` (:41-60), its tail recursion as a loop: a drawn card that does
/// not qualify draws again. The caller only calls it when some hand card qualifies, so it ends.
/// `superFlash` is display.
fn find_and_modify_card(g: &mut Game, better: bool) {
    loop {
        let c = random_hand_card(g);
        let card = &mut g.cards[c];
        let hit = if better {
            card.cost_for_turn > 0
        } else {
            card.cost > 0
        };
        if hit {
            card.cost = 0;
            card.cost_for_turn = 0;
            card.is_cost_modified = true;
            g.tally.note_random_cost(0, 1); // not Java: game::Tally
            return;
        }
    }
}

impl ActionClass for MadnessAction {
    const CLASS: &'static str = "actions.unique.MadnessAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-39).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            let mut better_possible = false;
            let mut possible = false;
            for &c in &g.player.hand {
                let card = &g.cards[c];
                if card.cost_for_turn > 0 {
                    better_possible = true;
                } else if card.cost > 0 {
                    possible = true;
                }
            }
            if better_possible || possible {
                find_and_modify_card(g, better_possible);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p))]
    }
}
