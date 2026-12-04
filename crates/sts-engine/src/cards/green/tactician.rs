//! Java: com/megacrit/cardcrawl/cards/green/Tactician.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Tactician`.
pub struct Tactician;

/// The generated id the class registers under (`CardId::Tactician`).
pub const ID: CardId = CardId::Tactician;

// `new Tactician()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Tactician {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-32): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `canUse(p, m)` (:35-38): never playable. `cantUseMessage` is display text.
    fn can_use(_g: &Game, _c: CardRef, _m: Option<MonRef>) -> bool {
        false
    }

    /// `triggerOnManualDiscard()` (:41-43): `addToTop(new GainEnergyAction(magicNumber))`.
    fn trigger_on_manual_discard(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        add_to_top(g, Action::GainEnergy(GainEnergyAction::new(magic)));
    }

    /// `upgrade()` (:51-58). The description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
