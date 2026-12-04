//! Java: com/megacrit/cardcrawl/cards/blue/ForceField.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ForceField`.
pub struct ForceField;

/// The generated id the class registers under (`CardId::ForceField`).
pub const ID: CardId = CardId::ForceField;

// `new ForceField()` (:15-31): the constructor's values come from the jar dump (`CardDef`).

// Private helpers to port, in source order:
//   configureCostsOnNewCard() (:33-39)

impl CardClass for ForceField {
    /// Everything it creates (GainBlockAction) is ported; its constructor reads the cards played (`on_construct`).
    const PORTED: bool = true;

    /// `new ForceField()` (:15-31): its reads of the game.
    fn on_construct(g: &Game, card: &mut Card) {
        // :28-30 `CardCrawlGame.dungeon != null && currMapNode != null`: a game in a run or a
        // combat. configureCostsOnNewCard() (:33-39).
        for &c in &g.am.cards_played_this_combat {
            if g.cards[c].card_type() == CardType::Power {
                abstract_card::update_cost(card, -1);
            }
        }
    }

    /// `triggerOnCardPlayed(c)` (:42-46).
    fn trigger_on_card_played(g: &mut Game, this: CardRef, played: CardRef) {
        if g.cards[played].card_type() == CardType::Power {
            abstract_card::update_cost(&mut g.cards[this], -1);
        }
    }

    /// `use(p, m)` (:49-51).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        let a = GainBlockAction::new(p, p, block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:54-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}
