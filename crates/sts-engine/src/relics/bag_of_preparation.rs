//! Java: com/megacrit/cardcrawl/relics/BagOfPreparation.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BagOfPreparation`.
pub struct BagOfPreparation;

/// The generated id the class registers under (`RelicId::BagOfPreparation`).
pub const ID: RelicId = RelicId::BagOfPreparation;

// `new BagOfPreparation()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BagOfPreparation {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-25): both at the bottom, after the opening draw:
    /// `DrawCardAction(p, 2)` is `this(source, 2, false)`.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let a = DrawCardAction::new(g, Some(Creature::Player), 2, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:28-30): the constructor (`new`)
}
