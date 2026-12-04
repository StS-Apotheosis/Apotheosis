//! Java: com/megacrit/cardcrawl/relics/FossilizedHelix.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::buffer_power;
use crate::relics::RelicClass;

/// `FossilizedHelix`.
pub struct FossilizedHelix;

/// The generated id the class registers under (`RelicId::FossilizedHelix`).
pub const ID: RelicId = RelicId::FossilizedHelix;

// `new FossilizedHelix()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for FossilizedHelix {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-27): both at the bottom (after the opening draw), then grayscale.
    fn at_battle_start(g: &mut Game, i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let p = buffer_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 1);
        add_to_bottom(g, Action::ApplyPower(a));
        g.player.relics[i].grayscale = true;
    }

    /// `justEnteredRoom(room)` (:30-32).
    fn just_entered_room(g: &mut Game, i: usize) {
        g.player.relics[i].grayscale = false;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:35-37): the constructor (`new`)
}
