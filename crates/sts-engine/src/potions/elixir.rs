//! Java: com/megacrit/cardcrawl/potions/Elixir.java

use crate::actions::Action;
use crate::actions::common::exhaust_action::ExhaustAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::PotionClass;

/// `Elixir`.
pub struct Elixir;

/// The generated id the class registers under (`PotionId::ElixirPotion`).
pub const ID: PotionId = PotionId::ElixirPotion;

// `new Elixir()` (:18-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for Elixir {
    /// Everything it creates (ExhaustAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-38).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            // `new ExhaustAction(false, true, true)`: amount 99, any number, zero allowed.
            add_to_bottom(
                g,
                Action::Exhaust(ExhaustAction::new(99, false, true, true)),
            );
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:25-31): text and potency (`getPotency`)
    //   getPotency (:41-43): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:46-48): the constructor (`new`)
}
