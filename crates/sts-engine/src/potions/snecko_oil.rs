//! Java: com/megacrit/cardcrawl/potions/SneckoOil.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::randomize_hand_cost_action::RandomizeHandCostAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `SneckoOil`.
pub struct SneckoOil;

/// The generated id the class registers under (`PotionId::SneckoOil`).
pub const ID: PotionId = PotionId::SneckoOil;

// `new SneckoOil()` (:16-19): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for SneckoOil {
    /// Everything it creates (DrawCardAction, RandomizeHandCostAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:30-35).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let d = DrawCardAction::new(g, Some(Creature::Player), potency, false);
            add_to_bottom(g, Action::DrawCard(d));
            add_to_bottom(g, Action::RandomizeHandCost(RandomizeHandCostAction::new()));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:22-27): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
