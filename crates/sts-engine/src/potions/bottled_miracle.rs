//! Java: com/megacrit/cardcrawl/potions/BottledMiracle.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{CardId, PotionId};
use crate::potions::{self, PotionClass};

/// `BottledMiracle`.
pub struct BottledMiracle;

/// The generated id the class registers under (`PotionId::BottledMiracle`).
pub const ID: PotionId = PotionId::BottledMiracle;

// `new BottledMiracle()` (:17-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for BottledMiracle {
    /// Everything it creates (MakeTempCardInHandAction, Miracle) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:32-36).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // :33
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let miracle = abstract_card::new_card(g, CardId::Miracle);
            let miracle = g.cards.push(miracle);
            let a = MakeTempCardInHandAction::new(g, miracle, potency);
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:24-29): text and potency (`getPotency`)
    //   getPotency (:39-41): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:44-46): the constructor (`new`)
}
