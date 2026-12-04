//! Java: com/megacrit/cardcrawl/cards/colorless/Metamorphosis.java
//!
//! A random generator (`docs/PORTING.md` step 7): its attacks come from the combat pools
//! (`returnTrulyRandomCardInCombat`), whose draw is the one choke point for an unported pick.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::helpers::card_library;
use crate::monsters::MonRef;

/// `Metamorphosis`.
pub struct Metamorphosis;

/// The generated id the class registers under (`CardId::Metamorphosis`).
pub const ID: CardId = CardId::Metamorphosis;

// `new Metamorphosis()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Metamorphosis {
    /// Ported in full (M3 track X): everything it creates (MakeTempCardInDrawPileAction and its
    /// effects, and the drawn attack, whose class the pool draw checks) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-44): `magicNumber` times a random attack from the combat pools
    /// (`makeCopy()` of the pool's instance, drawn now), made free for the combat when it costs
    /// more than 0, shuffled into the draw pile by `MakeTempCardInDrawPileAction(card, 1, true,
    /// true)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let mut i = 0;
        while i < g.cards[c].magic {
            let Some(id) =
                abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Attack))
            else {
                return;
            };
            let mut card = card_library::get_card_make_copy_in(g, id);
            if card.cost > 0 {
                card.cost = 0;
                card.cost_for_turn = 0;
                card.is_cost_modified = true;
            }
            let card = g.cards.push(card);
            let a = MakeTempCardInDrawPileAction::new4(card, 1, true, true);
            add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
            i += 1;
        }
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
