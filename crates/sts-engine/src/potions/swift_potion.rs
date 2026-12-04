//! Java: com/megacrit/cardcrawl/potions/SwiftPotion.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `SwiftPotion`.
pub struct SwiftPotion;

/// The generated id the class registers under (`PotionId::SwiftPotion`).
pub const ID: PotionId = PotionId::SwiftPotion;

// `new SwiftPotion()` (:14-17): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for SwiftPotion {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:28-30).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        // `new DrawCardAction(player, potency)`: `endTurnDraw` false.
        let d = DrawCardAction::new(g, Some(Creature::Player), potency, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    // Overrides with no logic to port:
    //   initializeData (:20-25): text and potency (`getPotency`)
    //   getPotency (:33-35): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:38-40): the constructor (`new`)
}
