//! Java: com/megacrit/cardcrawl/vfx/cardManip/ShowCardAndAddToDrawPileEffect.java   [FX(deferred)]
//!
//! DEFERRED (DESIGN §4.7): each constructor puts a card into the draw pile at once (on top, at
//! the bottom, or at a random spot drawn on `cardRandomRng`), and the effect holds its own card
//! object, `this.card`. After 1.5 s the completion (:114-123) calls
//! `souls.onToDeck(this.card, this.randomSpot, true)`, which R-FX runs at its release (the next
//! decision boundary, or, if one comes first, a draw after the player's turn is over or the next
//! turn start, before its draw) and R-SOUL lands at once: no insert (`visualOnly`),
//! `clearPowers`, then `hand.applyPowers()` in combat ([`soul_group::on_to_deck`]).
//!
//! The two constructors differ in which object goes into the pile:
//! - [`new`] (the six-argument form, :20-49, `MakeTempCardInDrawPileAction` below six cards):
//!   `this.card` is a stat-equivalent copy of the source card and is the card inserted; the
//!   source card is dropped;
//! - [`new_placed`] (:59-75, from six cards on): the source card is inserted, and `this.card` is
//!   a copy no pile holds, so the completion lands a soul on a card that was never located.
//!
//! The fields are `card`, `randomSpot` and `cardOffset` (Java declaration order, the effect's
//! `f` in the canonical dump); `cardOffset` only picks the screen position.

use crate::cards::abstract_card::CardAt;
use crate::cards::{Card, CardRef, abstract_card, soul_group};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::vfx::Effect;
use crate::vfx::card_manip::has_master_reality_power;

/// The draw-pile insert both constructors end with (:42-48, :68-74).
fn insert(g: &mut Game, c: CardRef, random_spot: bool, to_bottom: bool) {
    if to_bottom {
        // drawPile.addToBottom(c) (J:cards/CardGroup.java:508-510)
        g.player.draw.insert(0, c);
        g.know.draw.insert_bottom(c); // not Java: crate::know
    } else if random_spot {
        soul_group::add_to_random_spot_draw(g, c);
    } else {
        // drawPile.addToTop(c) (J:cards/CardGroup.java:504-506)
        g.player.draw.push(c);
        g.know.draw.push_top(Some(c)); // not Java: crate::know
    }
}

/// `new ShowCardAndAddToDrawPileEffect(srcCard, x, y, randomSpot, cardOffset, toBottom)`
/// (:20-49): `this.card = srcCard.makeStatEquivalentCopy()`, upgraded under MasterRealityPower,
/// goes into the draw pile. `src` is a card object no pile or holder has (the action's own copy);
/// `identifySpawnLocation`, the target position, `CardPoofEffect`, the draw scales and the sound
/// are display.
pub fn new(
    g: &mut Game,
    src: &mut Card,
    random_spot: bool,
    card_offset: bool,
    to_bottom: bool,
) -> Effect {
    let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Value(src));
    let card = g.cards.push(copy);
    let ty = g.cards[card].card_type();
    if ty != CardType::Curse && ty != CardType::Status && has_master_reality_power(g) {
        // :35-39 this.card.upgrade()
        abstract_card::upgrade_in(g, CardAt::Arena(card));
    }
    insert(g, card, random_spot, to_bottom);
    Effect::ShowCardAndAddToDrawPile {
        card,
        random_spot,
        card_offset,
    }
}

/// `new ShowCardAndAddToDrawPileEffect(srcCard, randomSpot, toBottom)` (:59-75): `this.card` is a
/// stat-equivalent copy of `src` that no pile holds, and `src` itself goes into the draw pile
/// (with no MasterRealityPower test). `cardOffset` keeps its initial `false`; the `MathUtils`
/// target position, `CardPoofEffect` and the draw scales are display.
pub fn new_placed(g: &mut Game, src: CardRef, random_spot: bool, to_bottom: bool) -> Effect {
    let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(src));
    let card = g.cards.push(copy);
    insert(g, src, random_spot, to_bottom);
    Effect::ShowCardAndAddToDrawPile {
        card,
        random_spot,
        card_offset: false,
    }
}

/// The completion (`update()` once `duration < 0`, :114-123): `card.shrink()` is display, then
/// `souls.onToDeck(card, randomSpot, true)` (visual only: no pile insert).
pub fn complete(g: &mut Game, card: CardRef, random_spot: bool) {
    soul_group::on_to_deck(g, card, random_spot, true);
}
