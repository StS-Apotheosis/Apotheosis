//! Java: com/megacrit/cardcrawl/cards/green/CloakAndDagger.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CloakAndDagger`.
pub struct CloakAndDagger;

/// The generated id the class registers under (`CardId::CloakAndDagger`).
pub const ID: CardId = CardId::CloakAndDagger;

// `new CloakAndDagger()` (:16-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CloakAndDagger {
    /// Everything it creates (GainBlockAction, MakeTempCardInHandAction, Shiv) is ported. `cardsToPreview` (a Shiv) is display only.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :36
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // :37, `new Shiv()`: the constructor reads the game (Accuracy).
        let shiv = abstract_card::new_card(g, CardId::Shiv);
        let shiv = g.cards.push(shiv);
        let a = MakeTempCardInHandAction::new(g, shiv, magic);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:41-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
