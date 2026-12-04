//! Java: com/megacrit/cardcrawl/actions/unique/ApotheosisAction.java   [CALLS(single)]
//!
//! Apotheosis: every card of the hand, the draw, discard and exhaust piles (in that order, each
//! from index 0) that `canUpgrade()` is upgraded and gets its `applyPowers()`. Cards in limbo,
//! the card in use and the card queue's are not visited.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_MED;

#[derive(Clone, Debug, PartialEq)]
pub struct ApotheosisAction {
    pub base: ActionBase,
}

impl ApotheosisAction {
    /// `new ApotheosisAction()` (:11-14): `ACTION_DUR_MED`, WAIT.
    pub fn new() -> Self {
        ApotheosisAction {
            base: ActionBase {
                duration: ACTION_DUR_MED,
                action_type: Some(ActionType::Wait),
                ..ActionBase::default()
            },
        }
    }
}

impl Default for ApotheosisAction {
    fn default() -> Self {
        Self::new()
    }
}

/// `upgradeAllCardsInGroup(cardGroup)` (:28-39), an enhanced-for over the pile: `superFlash` of
/// a hand card is display.
fn upgrade_all_cards_in_group(g: &mut Game, pile: Pile) {
    let mut i = 0;
    while i < card_group::pile(g, pile).len() {
        let cme_len = card_group::pile(g, pile).len();
        let c = card_group::pile(g, pile)[i];
        if abstract_card::can_upgrade(&g.cards[c]) {
            if !abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c)) {
                // Not Java: the gate stopped the episode (an unported class): run nothing of it.
                return;
            }
            abstract_card::apply_powers(g, c);
        }
        i += 1;
        crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
    }
}

impl ActionClass for ApotheosisAction {
    const CLASS: &'static str = "actions.unique.ApotheosisAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-26): done on the first call (the duration is `ACTION_DUR_MED` then).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_MED {
            upgrade_all_cards_in_group(g, Pile::Hand);
            upgrade_all_cards_in_group(g, Pile::Draw);
            upgrade_all_cards_in_group(g, Pile::Discard);
            upgrade_all_cards_in_group(g, Pile::Exhaust);
            self.base.is_done = true;
        }
    }
}
