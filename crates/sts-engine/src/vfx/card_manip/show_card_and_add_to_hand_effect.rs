//! Java: com/megacrit/cardcrawl/vfx/cardManip/ShowCardAndAddToHandEffect.java   [FX(ctor)]
//!
//! CTOR (DESIGN §4.7): both constructors put the card into the hand and run the hand's
//! bookkeeping at the call site, and the effect is never stored: its `update()` (:120-127) only
//! animates the card (`card.update()`) and times out, and nothing reads it in `effectList` but
//! its own spawn-position and sound counts (display). The oracle does not dump it (Canon's
//! `LOGIC_EFFECTS`: CTOR).

use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::vfx::card_manip::has_master_reality_power;

/// `new ShowCardAndAddToHandEffect(card, offsetX, offsetY)` (:19-45) and
/// `new ShowCardAndAddToHandEffect(card)` (:47-68), whose logic is the same: the positions, draw
/// scales and transparency, `playCardObtainSfx` (the first form) and `identifySpawnLocation`
/// (the second: a `CardPoofEffect` into `effectsQueue`, `MathUtils` positions past the fifth
/// effect) are display, and `UnlockTracker.markCardAsSeen` (the first form) is profile
/// bookkeeping.
pub fn new(g: &mut Game, card: CardRef) {
    let ty = g.cards[card].card_type();
    if ty != CardType::Curse && ty != CardType::Status && has_master_reality_power(g) {
        // :33-35, :56-58 card.upgrade()
        abstract_card::upgrade_in(g, CardAt::Arena(card));
    }
    card_group::add_to_hand(g, card);
    // card.triggerWhenCopied(): no class overrides it (the base body is empty,
    // J:cards/AbstractCard.java:2679-2680).
    card_group::refresh_hand_layout(g);
    card_group::apply_powers_hand(g);
    abstract_player::on_card_draw_or_discard(g);
    if has_power(g, Creature::Player, PowerId::Corruption) && ty == CardType::Skill {
        // (:42-44, :65-67): a skill made under Corruption costs 0 this turn.
        abstract_card::set_cost_for_turn(&mut g.cards[card], -9);
    }
}
