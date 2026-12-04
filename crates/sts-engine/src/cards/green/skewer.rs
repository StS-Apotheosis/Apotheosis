//! Java: com/megacrit/cardcrawl/cards/green/Skewer.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::skewer_action::SkewerAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Skewer`.
pub struct Skewer;

/// The generated id the class registers under (`CardId::Skewer`).
pub const ID: CardId = CardId::Skewer;

// `new Skewer()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Skewer {
    /// Everything it creates (SkewerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // The X-cost pattern (`WhirlwindAction`'s module docs).
        let card = &g.cards[c];
        let a = SkewerAction::new(
            Some(Creature::Player),
            m.map(Creature::Monster),
            card.damage,
            card.damage_type_for_turn,
            card.free_to_play_once,
            card.energy_on_use,
        );
        add_to_bottom(g, Action::Skewer(a));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:35-37): the constructor (`new`)
}
