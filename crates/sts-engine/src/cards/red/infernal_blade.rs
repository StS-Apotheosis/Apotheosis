//! Java: com/megacrit/cardcrawl/cards/red/InfernalBlade.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::helpers::card_library;
use crate::monsters::MonRef;

/// `InfernalBlade`.
pub struct InfernalBlade;

/// The generated id the class registers under (`CardId::InfernalBlade`).
pub const ID: CardId = CardId::InfernalBlade;

// `new InfernalBlade()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for InfernalBlade {
    /// Everything it creates is ported: MakeTempCardInHandAction and its effects, and the
    /// generated attack, whose class the pool draw checks (an unported pick ends the episode
    /// there, `abstract_dungeon::return_truly_random_card_in_combat`).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-35): a random attack from the combat pools (`makeCopy()` of the pool's
    /// instance), free this turn, into the hand.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let Some(id) =
            abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Attack))
        else {
            return;
        };
        let mut c = card_library::get_card_make_copy_in(g, id);
        abstract_card::set_cost_for_turn(&mut c, 0);
        let c = g.cards.push(c);
        let a = MakeTempCardInHandAction::new_centered(g, c, true);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
