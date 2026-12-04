//! Java: com/megacrit/cardcrawl/powers/CreativeAIPower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::helpers::card_library;
use crate::powers::{Power, PowerClass, PowerRef};

/// `CreativeAIPower`.
pub struct CreativeAIPower;

/// The generated id the class registers under (`PowerId::CreativeAI`).
pub const ID: PowerId = PowerId::CreativeAI;

/// `new CreativeAIPower(owner, amt)` (:16-23).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for CreativeAIPower {
    /// A random generator (`docs/PORTING.md` step 7): its Power cards come from the combat
    /// pools (`returnTrulyRandomCardInCombat`), whose draw is the one choke point for an
    /// unported pick; MakeTempCardInHandAction (which gates its template too) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:26-31).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // `this.amount` is read at each test of the loop condition
        let mut i = 0;
        while i < g.powers[p].amount {
            let Some(id) =
                abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Power))
            else {
                return;
            };
            // `.makeCopy()` of the pool's instance
            let card = card_library::get_card_make_copy_in(g, id);
            let card = g.cards.push(card);
            let a = MakeTempCardInHandAction::new(g, card, 1);
            add_to_bottom(g, Action::MakeTempCardInHand(a));
            i += 1;
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:34-40): text
}
