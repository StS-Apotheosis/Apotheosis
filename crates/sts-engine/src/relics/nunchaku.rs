//! Java: com/megacrit/cardcrawl/relics/Nunchaku.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Nunchaku`.
pub struct Nunchaku;

/// The generated id the class registers under (`RelicId::Nunchaku`).
pub const ID: RelicId = RelicId::Nunchaku;

// `new Nunchaku()` (:14-17): `Relic::make_copy` builds the object from the jar dump (its
// `counter = 0` is the dump's counter).

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:24-26)

impl RelicClass for Nunchaku {
    /// Everything it creates (RelicAboveCreatureAction, GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:29-39): every tenth attack (the counter carries across
    /// turns and combats), one energy at the bottom. `counter++` is a Java int increment.
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_add(1);
            if r.counter % 10 == 0 {
                r.counter = 0;
                // flash: cosmetic
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
            }
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:42-44): the constructor (`new`)
}
