//! Java: com/megacrit/cardcrawl/cards/tempCards/Miracle.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Miracle`.
pub struct Miracle;

/// The generated id the class registers under (`CardId::Miracle`).
pub const ID: CardId = CardId::Miracle;

// `new Miracle()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Miracle {
    /// Everything it creates (two VFXActions, GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-47): two VFXActions, then two energy when upgraded, else one.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37-39 `!Settings.DISABLE_EFFECTS` holds: the pinned profile has "Particle Effects"
        // false (data/profile/profile.json; J:core/Settings.java:380). VFXAction(
        // BorderFlashEffect): cosmetic, it occupies a queue slot.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :41 VFXAction(MiracleEffect): cosmetic, it occupies a queue slot.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let energy = if g.cards[c].upgraded { 2 } else { 1 };
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(energy)));
    }

    /// `upgrade()` (:50-56): the name; the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:59-61): the constructor (`new`)
}
