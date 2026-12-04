//! Java: com/megacrit/cardcrawl/relics/MummifiedHand.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::{rng, site};

/// `MummifiedHand`.
pub struct MummifiedHand;

/// The generated id the class registers under (`RelicId::MummifiedHand`).
pub const ID: RelicId = RelicId::MummifiedHand;

// `new MummifiedHand()` (:16-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MummifiedHand {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:26-67): a Power card puts a RelicAbove placeholder on top,
    /// then sets `costForTurn` to 0 on a random hand card with `cost > 0`, `costForTurn > 0` and
    /// not `freeToPlayOnce`, leaving out every card in the card queue (`groupCopy.remove(card)`:
    /// by identity, AbstractCard has no `equals`). The used card is still in the hand here
    /// (`AbstractPlayer.useCard` removes it after `new UseCardAction`), but its item is still at
    /// the head of the card queue, so it is left out. One `cardRandomRng.random(0, size - 1)`
    /// draw, only when a card is left. The logger lines are not logic.
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() != CardType::Power {
            return;
        }
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // `groupCopy`, in the reusable scratch list (no allocation).
        let mut group_copy = std::mem::take(&mut g.scratch.cards);
        group_copy.clear();
        for &c in &g.player.hand {
            let k = &g.cards[c];
            if k.cost > 0 && k.cost_for_turn > 0 && !k.free_to_play_once {
                group_copy.push(c);
            }
        }
        for item in &g.am.card_queue {
            if let Some(qc) = item.card
                && let Some(pos) = group_copy.iter().position(|&c| c == qc)
            {
                group_copy.remove(pos);
            }
        }
        if !group_copy.is_empty() {
            let n = group_copy.len() as i32;
            let k = rng!(
                g,
                CardRandomRng.random_range(0, n - 1),
                site!("MummifiedHand#onUseCard")
            );
            let c = group_copy[k as usize];
            abstract_card::set_cost_for_turn(&mut g.cards[c], 0);
            g.tally.note_random_cost(0, 0); // not Java: game::Tally
        }
        group_copy.clear();
        g.scratch.cards = group_copy;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:70-72): the constructor (`new`)
}
