//! Java: com/megacrit/cardcrawl/cards/red/Whirlwind.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::whirlwind_action::WhirlwindAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Whirlwind`.
pub struct Whirlwind;

/// The generated id the class registers under (`CardId::Whirlwind`).
pub const ID: CardId = CardId::Whirlwind;

// `new Whirlwind()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Whirlwind {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33): the X-cost pattern (`WhirlwindAction`'s module docs).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        let a = WhirlwindAction::new(
            md,
            card.damage_type_for_turn,
            card.free_to_play_once,
            card.energy_on_use,
        );
        add_to_bottom(g, Action::Whirlwind(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
