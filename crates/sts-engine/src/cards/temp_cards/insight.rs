//! Java: com/megacrit/cardcrawl/cards/tempCards/Insight.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Insight`.
pub struct Insight;

/// The generated id the class registers under (`CardId::Insight`).
pub const ID: CardId = CardId::Insight;

// `new Insight()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Insight {
    /// Everything it creates (VFXAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37-41 VFXAction(LightBulbEffect) (the duration differs by FAST_MODE, a cosmetic
        // action's own time): a queue slot either way
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
