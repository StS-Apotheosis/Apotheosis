//! Java: com/megacrit/cardcrawl/actions/common/UpgradeRandomCardAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{abstract_card, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct UpgradeRandomCardAction {
    pub base: ActionBase,
}

impl UpgradeRandomCardAction {
    /// `new UpgradeRandomCardAction()` (:13-17): `p = AbstractDungeon.player`.
    pub fn new() -> Self {
        UpgradeRandomCardAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl Default for UpgradeRandomCardAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for UpgradeRandomCardAction {
    const CLASS: &'static str = "actions.common.UpgradeRandomCardAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-45).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
            } else {
                // `new CardGroup(UNSPECIFIED)`, in the reusable scratch list (no allocation).
                let mut upgradeable = std::mem::take(&mut g.scratch.cards);
                upgradeable.clear();
                for &c in &g.player.hand {
                    // `c.canUpgrade()`: the class's (Searing Blow's is always true).
                    let card = &g.cards[c];
                    if abstract_card::can_upgrade(card) && card.card_type() != CardType::Status {
                        // upgradeable.addToTop(c)
                        upgradeable.push(c);
                    }
                }
                if !upgradeable.is_empty() {
                    // upgradeable.shuffle(): shuffleRng (J:cards/CardGroup.java:619-621)
                    card_group::shuffle(g, &mut upgradeable);
                    let c = upgradeable[0];
                    // superFlash: cosmetic. Not Java: when the gate stopped the episode (an
                    // unported class), nothing of the card runs.
                    if abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c)) {
                        abstract_card::apply_powers(g, c);
                    }
                }
                upgradeable.clear();
                g.scratch.cards = upgradeable;
                self.base.is_done = true;
            }
        } else {
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(Creature::Player))]
    }
}
