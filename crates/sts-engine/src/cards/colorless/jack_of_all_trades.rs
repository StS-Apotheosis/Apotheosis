//! Java: com/megacrit/cardcrawl/cards/colorless/JackOfAllTrades.java
//!
//! A random generator (`docs/PORTING.md` step 7): its cards come from the colorless pool
//! (`returnTrulyRandomColorlessCardInCombat(cardRandomRng)`), whose draw is the one choke point for
//! an unported pick.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::helpers::card_library;
use crate::monsters::MonRef;

/// `JackOfAllTrades`.
pub struct JackOfAllTrades;

/// The generated id the class registers under (`CardId::JackOfAllTrades`).
pub const ID: CardId = CardId::JackOfAllTrades;

// `new JackOfAllTrades()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for JackOfAllTrades {
    /// Ported in full (M3 track X): everything it creates (MakeTempCardInHandAction and its
    /// effects, and the drawn colorless card, whose class the pool draw checks) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-40): a random colorless card (`makeCopy()` of the pool's instance, drawn
    /// now) into the hand through `MakeTempCardInHandAction(c, 1)`; upgraded, a second one (drawn
    /// after the first action is queued).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let Some(id) = abstract_dungeon::return_truly_random_colorless_card_in_combat(g) else {
            return;
        };
        let k = card_library::get_card_make_copy_in(g, id);
        let k = g.cards.push(k);
        let a = MakeTempCardInHandAction::new(g, k, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
        if g.cards[c].upgraded {
            let Some(id) = abstract_dungeon::return_truly_random_colorless_card_in_combat(g) else {
                return;
            };
            let k = card_library::get_card_make_copy_in(g, id);
            let k = g.cards.push(k);
            let a = MakeTempCardInHandAction::new(g, k, 1);
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    /// `upgrade()` (:43-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}
