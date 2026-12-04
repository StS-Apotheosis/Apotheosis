//! Java: com/megacrit/cardcrawl/cards/blue/Dualcast.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::evoke_orb_action::EvokeOrbAction;
use crate::actions::defect::evoke_without_removing_orb_action::EvokeWithoutRemovingOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Dualcast`.
pub struct Dualcast;

/// The generated id the class registers under (`CardId::Dualcast`).
pub const ID: CardId = CardId::Dualcast;

// `new Dualcast()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Dualcast {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-37).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // AnimateOrbAction(1): a cosmetic placeholder holds its queue slot.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateOrb));
        let a = EvokeWithoutRemovingOrbAction::new(1);
        add_to_bottom(g, Action::EvokeWithoutRemovingOrb(a));
        // AnimateOrbAction(1)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateOrb));
        add_to_bottom(g, Action::EvokeOrb(EvokeOrbAction::new(1)));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
