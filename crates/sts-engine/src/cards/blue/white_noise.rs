//! Java: com/megacrit/cardcrawl/cards/blue/WhiteNoise.java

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

/// `WhiteNoise`.
pub struct WhiteNoise;

/// The generated id the class registers under (`CardId::WhiteNoise`).
pub const ID: CardId = CardId::WhiteNoise;

// `new WhiteNoise()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WhiteNoise {
    /// Everything it creates is ported: MakeTempCardInHandAction, and the generated Power, whose
    /// class the pool draw checks (an unported pick ends the episode there,
    /// `abstract_dungeon::return_truly_random_card_in_combat`); every blue Power is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-35).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :32 `returnTrulyRandomCardInCombat(POWER).makeCopy()`
        let Some(id) =
            abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Power))
        else {
            return;
        };
        let mut c = card_library::get_card_make_copy_in(g, id);
        abstract_card::set_cost_for_turn(&mut c, 0); // :33
        let c = g.cards.push(c);
        // :34
        let a = MakeTempCardInHandAction::new_centered(g, c, true);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card); // :40
            abstract_card::upgrade_base_cost(card, 0); // :41
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
