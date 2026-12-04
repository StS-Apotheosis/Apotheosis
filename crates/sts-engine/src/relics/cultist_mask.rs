//! Java: com/megacrit/cardcrawl/relics/CultistMask.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CultistMask`.
pub struct CultistMask;

/// The generated id the class registers under (`RelicId::CultistMask`).
pub const ID: RelicId = RelicId::CultistMask;

// `new CultistMask()` (:11-13): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for CultistMask {
    /// Everything it creates (RelicAboveCreatureAction, SFXAction, TalkAction) is ported: all
    /// three are display, but each takes a queue slot.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-26): a placeholder, a sound and a speech bubble, at the bottom.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // SFXAction("VO_CULTIST_1A")
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // TalkAction(true, DESCRIPTIONS[1], 1.0F, 2.0F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:29-31): the constructor (`new`)
}
