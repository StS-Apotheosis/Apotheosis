//! Java: com/megacrit/cardcrawl/actions/common/ShuffleAction.java   [CALLS(single)]
//!
//! Shuffles a card group on `shuffleRng` (`CardGroup.shuffle()`, J:cards/CardGroup.java:619-621),
//! after every relic's `onShuffle` when `triggerRelics`. Its one in-scope user is Deep Breath, on
//! the draw pile, so `group` is one of the player's piles; a shuffled draw pile forgets every
//! known position (`crate::know`).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::game::Game;
use crate::relics;

#[derive(Clone, Debug, PartialEq)]
pub struct ShuffleAction {
    pub base: ActionBase,
    /// `CardGroup group`: the player's pile it is.
    pub group: Pile,
    pub trigger_relics: bool,
}

impl ShuffleAction {
    /// `new ShuffleAction(theGroup, trigger)` (:16-22); the one-argument form (:12-14) passes
    /// `false`. `setValues(null, null, 0)`, then duration 0, SHUFFLE.
    pub fn new(the_group: Pile, trigger: bool) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, None, 0);
        base.duration = 0.0;
        base.action_type = Some(ActionType::Shuffle);
        ShuffleAction {
            base,
            group: the_group,
            trigger_relics: trigger,
        }
    }
}

impl ActionClass for ShuffleAction {
    const CLASS: &'static str = "actions.common.ShuffleAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("group", FieldType::Cards),
        FieldDecl::new("triggerRelics", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-34).
    fn update(&mut self, g: &mut Game) {
        if self.trigger_relics {
            // An enhanced-for over the relics.
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_shuffle(g, i);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        let mut cards = std::mem::take(card_group::pile_mut(g, self.group));
        card_group::shuffle(g, &mut cards);
        *card_group::pile_mut(g, self.group) = cards;
        if self.group == Pile::Draw {
            // Not Java (`crate::know`): a shuffled draw pile.
            g.know.draw.reset(g.player.draw.len());
            g.tally.shuffles_full += 1; // not Java: game::Tally
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.cards(card_group::pile(cx.g, self.group)),
            Value::Bool(self.trigger_relics),
        ]
    }

    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in card_group::pile(g, self.group) {
            v(c);
        }
    }
}
