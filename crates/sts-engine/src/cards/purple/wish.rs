//! Java: com/megacrit/cardcrawl/cards/purple/Wish.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::choose_one_action::ChooseOneAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Wish`.
pub struct Wish;

/// The generated id the class registers under (`CardId::Wish`).
pub const ID: CardId = CardId::Wish;

// `new Wish()` (:18-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Wish {
    /// Everything it creates (ChooseOneAction and its three option cards) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-51).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        // `stanceChoices`: new BecomeAlmighty(), FameAndFortune(), LiveForever(), upgraded with
        // the Wish; cards in no pile, held by the action.
        let mut choices = Vec::with_capacity(3);
        for id in [
            CardId::BecomeAlmighty,
            CardId::FameAndFortune,
            CardId::LiveForever,
        ] {
            // :41-43 `new BecomeAlmighty()` and the like: a card made by id
            // (docs/PORTING.md "Copying a card").
            let mut card = abstract_card::new_card(g, id);
            if upgraded {
                abstract_card::upgrade(&mut card);
            }
            choices.push(g.cards.push(card));
        }
        add_to_bottom(g, Action::ChooseOne(ChooseOneAction::new(choices)));
    }

    /// `applyPowers()` (:54-55).
    fn apply_powers(_g: &mut Game, _c: CardRef) {
        // An empty override: the card's numbers are never modified.
    }

    /// `calculateCardDamage(mo)` (:58-59).
    fn calculate_card_damage(_g: &mut Game, _c: CardRef, _mo: Option<MonRef>) {
        // An empty override.
    }

    /// `upgrade()` (:62-69).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 5);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:72-74): the constructor (`new`)
}
