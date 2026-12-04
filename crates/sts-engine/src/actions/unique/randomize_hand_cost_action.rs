//! Java: com/megacrit/cardcrawl/actions/unique/RandomizeHandCostAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::{rng, site};

#[derive(Clone, Debug, PartialEq)]
pub struct RandomizeHandCostAction {
    pub base: ActionBase,
}

impl RandomizeHandCostAction {
    /// `new RandomizeHandCostAction()` (:13-17): `p = AbstractDungeon.player`.
    pub fn new() -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        RandomizeHandCostAction { base }
    }
}

impl Default for RandomizeHandCostAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for RandomizeHandCostAction {
    const CLASS: &'static str = "actions.unique.RandomizeHandCostAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-38).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // A for-each over `p.hand.group`: the body changes cards, not the list.
            let mut i = 0;
            while i < g.player.hand.len() {
                let c = g.player.hand[i];
                if g.cards[c].cost >= 0 {
                    let new_cost = rng!(
                        g,
                        CardRandomRng.random(3),
                        site!("RandomizeHandCostAction#update")
                    );
                    g.tally.note_random_cost(new_cost, 1); // not Java: game::Tally
                    if g.cards[c].cost != new_cost {
                        let card = &mut g.cards[c];
                        card.cost = new_cost;
                        card.cost_for_turn = card.cost;
                        card.is_cost_modified = true;
                    }
                }
                i += 1;
            }
            self.base.is_done = true;
        } else {
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(Creature::Player))]
    }
}
