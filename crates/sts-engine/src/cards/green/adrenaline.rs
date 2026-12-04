//! Java: com/megacrit/cardcrawl/cards/green/Adrenaline.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Adrenaline`.
pub struct Adrenaline;

/// The generated id the class registers under (`CardId::Adrenaline`).
pub const ID: CardId = CardId::Adrenaline;

// `new Adrenaline()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Adrenaline {
    /// Everything it creates (GainEnergyAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-42).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :34 the VFXAction (a cosmetic action that stays in the queue)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        if g.cards[c].upgraded {
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
        } else {
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
        let d = DrawCardAction::new(g, Some(Creature::Player), 2, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:45-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :48-49 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
