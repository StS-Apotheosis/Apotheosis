//! Java: com/megacrit/cardcrawl/relics/OrnamentalFan.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `OrnamentalFan`.
pub struct OrnamentalFan;

/// The generated id the class registers under (`RelicId::OrnamentalFan`).
pub const ID: RelicId = RelicId::OrnamentalFan;

// `new OrnamentalFan()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for OrnamentalFan {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:23-25).
    fn at_turn_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `onUseCard(card, action)` (:28-38): every third Attack of a turn (`counter % 3 == 0`,
    /// Java's truncating `%`; `counter++` is Java int arithmetic) resets the counter and queues a
    /// RelicAbove placeholder, then 4 block, at the bottom.
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_add(1);
            if r.counter % 3 == 0 {
                // flash: cosmetic
                r.counter = 0;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), 4);
                add_to_bottom(g, Action::GainBlock(a));
            }
        }
    }

    /// `onVictory()` (:41-43).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:46-48): the constructor (`new`)
}
