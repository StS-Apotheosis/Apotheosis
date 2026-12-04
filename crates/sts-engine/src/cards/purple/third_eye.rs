//! Java: com/megacrit/cardcrawl/cards/purple/ThirdEye.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::scry_action::ScryAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ThirdEye`.
pub struct ThirdEye;

/// The generated id the class registers under (`CardId::ThirdEye`).
pub const ID: CardId = CardId::ThirdEye;

// `new ThirdEye()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ThirdEye {
    /// Everything it creates (a VFXAction, GainBlockAction, ScryAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-42): `p` is the player, never null, so the VFXAction is always queued (:36-38);
    /// then the block and the scry (its constructor reads Golden Eye now).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // VFXAction(ThirdEyeEffect): cosmetic, it occupies a queue slot.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let a = ScryAction::new(g, magic);
        add_to_bottom(g, Action::Scry(a));
    }

    /// `upgrade()` (:45-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
