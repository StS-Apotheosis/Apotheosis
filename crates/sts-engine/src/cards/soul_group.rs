//! Java: com/megacrit/cardcrawl/cards/SoulGroup.java and com/megacrit/cardcrawl/cards/Soul.java
//! under R-SOUL (DESIGN §4.12): each call inserts the card into its pile exactly as Java does,
//! then the soul **arrives immediately**: for the draw and discard piles `card.clearPowers()`
//! (the discard arrival also `teleportToDiscardPile`), then `hand.applyPowers()` in combat
//! (J:cards/Soul.java:202-235). `SoulGroup.isActive()` is therefore always false.

use crate::cards::{CardRef, abstract_card, card_group};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::rng;
use crate::site;

/// Where a soul's card was sent (the `group` of J:cards/Soul.java).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrival {
    DrawPile,
    DiscardPile,
    MasterDeck,
}

/// The arrival block of `Soul.update()` (:202-236) for a card still in its target pile.
fn arrive(g: &mut Game, c: CardRef, at: Arrival) {
    match at {
        Arrival::DrawPile => {
            // targetDrawScale, setAngle, lighten: UI
            abstract_card::clear_powers(&mut g.cards[c]);
            // combatDeckPanel.pop: UI
        }
        Arrival::DiscardPile => {
            abstract_card::clear_powers(&mut g.cards[c]);
            // teleportToDiscardPile (:2601-2612): positions, then onMoveToDiscard()
            abstract_card::on_move_to_discard(g, c);
            // discardPilePanel.pop: UI
        }
        Arrival::MasterDeck => {
            // setAngle, targetDrawScale (:210-213): UI; no clearPowers
        }
    }
    if g.room.phase == RoomPhase::Combat {
        card_group::apply_powers_hand(g);
    }
}

/// `SoulGroup.obtain(card, obtainCard)` (:68-91) → `Soul.obtain(card)` (J:cards/Soul.java:150-162):
/// with `obtainCard` the card joins the master deck (`masterDeck.addToTop(card)`, an append,
/// J:cards/CardGroup.java:504-506; the Hoarder mod's two copies are off), as a value copied from
/// the arena (the arena object stays, held by nothing). Every in-scope caller passes `true`
/// (the two obtain effects); the sound and the soul pool are display.
pub fn obtain(g: &mut Game, c: CardRef, obtain_card: bool) {
    if obtain_card {
        let card = g.cards[c].clone();
        g.player.master_deck.push(card);
    }
    arrive(g, c, Arrival::MasterDeck);
}

/// `SoulGroup.discard(card, visualOnly)` (:22-41) → `Soul.discard` (J:cards/Soul.java:66-83).
pub fn discard(g: &mut Game, c: CardRef, visual_only: bool) {
    if !visual_only {
        g.player.discard.push(c);
    }
    arrive(g, c, Arrival::DiscardPile);
}

/// `SoulGroup.empower(card)` (:47-66) → `Soul.empower` (J:cards/Soul.java:141-148). The soul
/// has no pile (`group = null`): it inserts the card nowhere, and its arrival (:202-207) adds an
/// `EmpowerEffect` (sound, circles and a screen shake: cosmetic) and returns before the
/// `hand.applyPowers()` of the pile arrivals. So nothing of it is logic; the card is held by no
/// pile afterwards. `untip`, `unhover`, the sound and the flight's `MathUtils` draws are cosmetic.
pub fn empower(_g: &mut Game, _c: CardRef) {}

/// `SoulGroup.shuffle(card, isInvisible)` (:94-115) → `Soul.shuffle` (:89-106).
pub fn shuffle(g: &mut Game, c: CardRef, _is_invisible: bool) {
    g.player.draw.push(c);
    // Not Java (`crate::know`): the shuffled discard pile's cards arrive in a hidden order.
    g.know.draw.push_top(None);
    arrive(g, c, Arrival::DrawPile);
}

/// `SoulGroup.onToDeck(card, randomSpot, visualOnly)` (:138-157) → `Soul.onToDeck` (:108-124).
pub fn on_to_deck(g: &mut Game, c: CardRef, random_spot: bool, visual_only: bool) {
    if !visual_only {
        if random_spot {
            add_to_random_spot_draw(g, c);
        } else {
            g.player.draw.push(c);
            g.know.draw.push_top(Some(c)); // not Java: crate::know
        }
    }
    arrive(g, c, Arrival::DrawPile);
}

/// `SoulGroup.onToBottomOfDeck(card)` (:117-136) → `Soul.onToBottomOfDeck` (:130-139).
pub fn on_to_bottom_of_deck(g: &mut Game, c: CardRef) {
    g.player.draw.insert(0, c);
    g.know.draw.insert_bottom(c); // not Java: crate::know
    arrive(g, c, Arrival::DrawPile);
}

/// `drawPile.addToRandomSpot(c)` (J:cards/CardGroup.java:512-518).
pub fn add_to_random_spot_draw(g: &mut Game, c: CardRef) {
    if g.player.draw.is_empty() {
        g.player.draw.push(c);
        g.know.draw.push_top(None); // not Java: crate::know (an empty pile: nothing is known)
    } else {
        let n = g.player.draw.len() as i32;
        let i = rng!(
            g,
            CardRandomRng.random(n - 1),
            site!("CardGroup#addToRandomSpot")
        );
        g.player.draw.insert(i as usize, c);
        g.know.draw.insert_random(); // not Java: crate::know
    }
}
