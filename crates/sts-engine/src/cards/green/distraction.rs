//! Java: com/megacrit/cardcrawl/cards/green/Distraction.java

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

/// `Distraction`.
pub struct Distraction;

/// The generated id the class registers under (`CardId::Distraction`).
pub const ID: CardId = CardId::Distraction;

// `new Distraction()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Distraction {
    /// Everything it creates (MakeTempCardInHandAction, the generated skill, whose class the
    /// pool draw checks) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-35): a random Skill from the combat pools (`makeCopy()` of the pool's
    /// instance), `setCostForTurn(-99)` (0 this turn), into the hand by
    /// `MakeTempCardInHandAction(c, true)` at the bottom. A random generator (docs/PORTING.md
    /// step 7): an unported pick stops the episode at the draw
    /// (`abstract_dungeon::return_truly_random_card_in_combat`).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let Some(id) =
            abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Skill))
        else {
            return;
        };
        let mut c = card_library::get_card_make_copy_in(g, id);
        abstract_card::set_cost_for_turn(&mut c, -99);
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
