//! Java: com/megacrit/cardcrawl/relics/Anchor.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Anchor`.
pub struct Anchor;

/// The generated id the class registers under (`RelicId::Anchor`).
pub const ID: RelicId = RelicId::Anchor;

// `new Anchor()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Anchor {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-27): both at the bottom (after the opening draw), then grayscale.
    fn at_battle_start(g: &mut Game, i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), 10);
        add_to_bottom(g, Action::GainBlock(a));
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
