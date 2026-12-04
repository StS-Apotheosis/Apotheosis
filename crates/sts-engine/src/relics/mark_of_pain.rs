//! Java: com/megacrit/cardcrawl/relics/MarkOfPain.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::RelicClass;

/// `MarkOfPain`.
pub struct MarkOfPain;

/// The generated id the class registers under (`RelicId::MarkOfPain`).
pub const ID: RelicId = RelicId::MarkOfPain;

// `new MarkOfPain()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MarkOfPain {
    /// Everything it creates (MakeTempCardInDrawPileAction and its
    /// ShowCardAndAddToDrawPileEffect, Wound) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-26): two Wounds shuffled into the draw pile. `flash()` only sets
    /// the relic's `flashTimer` (display); the `RelicAboveCreatureAction` is a cosmetic
    /// placeholder.
    fn at_battle_start(g: &mut Game, _i: usize) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let wound = abstract_card::make_copy(CardId::Wound, &mut g.ids);
        let wound = g.cards.push(wound);
        let a = MakeTempCardInDrawPileAction::new4(wound, 2, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `onEquip()` (:29-31): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:34-36): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:39-41): the constructor (`new`)
}
