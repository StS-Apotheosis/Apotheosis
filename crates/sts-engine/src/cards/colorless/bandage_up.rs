//! Java: com/megacrit/cardcrawl/cards/colorless/BandageUp.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BandageUp`.
pub struct BandageUp;

/// The generated id the class registers under (`CardId::BandageUp`).
pub const ID: CardId = CardId::BandageUp;

// `new BandageUp()` (:14-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BandageUp {
    /// Ported in full (M3 track X): everything it creates (HealAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::Heal(HealAction::new(p, p, magic)));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
