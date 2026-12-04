//! Java: com/megacrit/cardcrawl/potions/CunningPotion.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card::{self, CardAt};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{CardId, PotionId};
use crate::potions::{self, PotionClass};

/// `CunningPotion`.
pub struct CunningPotion;

/// The generated id the class registers under (`PotionId::CunningPotion`).
pub const ID: PotionId = PotionId::CunningPotion;

// `new CunningPotion()` (:19-32): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for CunningPotion {
    /// Everything it creates (MakeTempCardInHandAction, Shiv) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:43-49).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // :44 `new Shiv()`: the constructor reads the game (Accuracy).
        let mut shiv = abstract_card::new_card(g, CardId::Shiv);
        // :45
        abstract_card::upgrade_in(g, CardAt::Value(&mut shiv));
        if g.room.phase == RoomPhase::Combat {
            // :47 `shiv.makeStatEquivalentCopy()`, `this.potency` copies
            let potency = potions::potency(g, slot);
            let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Value(&mut shiv));
            let card = g.cards.push(copy);
            let a = MakeTempCardInHandAction::new(g, card, potency);
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:35-40): text and potency (`getPotency`)
    //   getPotency (:52-54): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:57-59): the constructor (`new`)
}
