//! Java: com/megacrit/cardcrawl/cards/blue/Turbo.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Turbo`.
pub struct Turbo;

/// The generated id the class registers under (`CardId::Turbo`).
pub const ID: CardId = CardId::Turbo;

// `new Turbo()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Turbo {
    /// Everything it creates (GainEnergyAction, MakeTempCardInDiscardAction, Void) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(magic)));
        // `new VoidCard()`: a fresh template (the constructor's values are the class's makeCopy)
        let tmpl = abstract_card::make_copy(CardId::Void, &mut g.ids);
        let tmpl = g.cards.push(tmpl);
        let a = MakeTempCardInDiscardAction::new(tmpl, 1);
        add_to_bottom(g, Action::MakeTempCardInDiscard(a));
    }

    /// `upgrade()` (:40-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription / initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
