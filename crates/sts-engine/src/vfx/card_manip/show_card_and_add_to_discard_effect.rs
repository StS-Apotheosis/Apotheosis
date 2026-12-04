//! Java: com/megacrit/cardcrawl/vfx/cardManip/ShowCardAndAddToDiscardEffect.java   [FX(deferred)]
//!
//! The one-argument constructor (:36-48) puts the card into the discard pile at once
//! (`discardPile.addToTop(card)`, :47) and the effect holds it. After 1.5 s the completion
//! (:82-91) calls `souls.discard(card, true)`, which R-FX runs at its release (the next decision
//! boundary, or, if one comes first, a draw after the player's turn is over or the next turn
//! start) and R-SOUL lands at once: `clearPowers`, `teleportToDiscardPile` (`onMoveToDiscard`), then
//! `hand.applyPowers()` in combat ([`soul_group::discard`]). Java's soul lands whether or not the
//! card is still in the discard pile (`Soul.isCarryingCard` false only ends the flight early,
//! J:cards/Soul.java:182-199, 236-257), so a card reshuffled and drawn in the same step gets its
//! attributes reset in the hand.
//!
//! [`Effect::ShowCardAndAddToDiscard`] holds one card object. The three-argument form (:18-34,
//! [`new_copy`]: `MakeTempCardInHandAction`'s cards past a full hand) fits it as well: there the
//! effect holds a stat-equivalent copy of the source card that no pile holds (the source card is
//! what goes into the discard pile), so its completion lands a soul on a card that was never
//! located.

use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card, soul_group};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::vfx::Effect;
use crate::vfx::card_manip::has_master_reality_power;

/// `new ShowCardAndAddToDiscardEffect(card)` (:36-48): the effect to add to `effectList`.
/// `identifySpawnLocation` (:50-80) only places the card on screen (with `MathUtils.random` past
/// the fifth effect: unseeded and cosmetic); `CardPoofEffect`, the draw scales and the sound are
/// cosmetic.
pub fn new(g: &mut Game, card: CardRef) -> Effect {
    let ty = g.cards[card].card_type();
    if ty != CardType::Curse && ty != CardType::Status && has_master_reality_power(g) {
        // :43-45 card.upgrade()
        abstract_card::upgrade_in(g, CardAt::Arena(card));
    }
    g.player.discard.push(card);
    Effect::ShowCardAndAddToDiscard { card }
}

/// `new ShowCardAndAddToDiscardEffect(srcCard, x, y)` (:18-34): the effect holds a new
/// stat-equivalent copy of `src` (upgraded under MasterRealityPower), and `src` itself goes on
/// top of the discard pile. The position, `CardPoofEffect`, the draw scales and the sound are
/// cosmetic.
pub fn new_copy(g: &mut Game, src: CardRef) -> Effect {
    let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(src));
    let card = g.cards.push(copy);
    let ty = g.cards[card].card_type();
    if ty != CardType::Curse && ty != CardType::Status && has_master_reality_power(g) {
        // :27-31 this.card.upgrade()
        abstract_card::upgrade_in(g, CardAt::Arena(card));
    }
    g.player.discard.push(src);
    Effect::ShowCardAndAddToDiscard { card }
}

/// The completion of a `ShowCardAndAddToDiscardEffect` (`update()` once `duration < 0`,
/// :82-91): `card.shrink()` is cosmetic, then `souls.discard(card, true)` (visual only: no pile
/// insert).
pub fn complete(g: &mut Game, card: CardRef) {
    // Coverage only (the scans are compiled out without the feature): the card left the discard
    // pile since the effect was made (in M1: an EmptyDeckShuffle in the same step), and maybe
    // was drawn too. The three-argument form's copy was never in a pile: not counted.
    #[cfg(feature = "coverage")]
    if !g.player.discard.contains(&card)
        && [
            &g.player.hand,
            &g.player.draw,
            &g.player.exhaust,
            &g.player.limbo,
        ]
        .iter()
        .any(|p| p.contains(&card))
    {
        use crate::coverage::Cov;
        crate::cov!(g, Cov::ShowCardMovedBeforeRelease);
        if g.player.hand.contains(&card) {
            crate::cov!(g, Cov::DiscardSoulHitsHandCard);
        }
    }
    soul_group::discard(g, card, true);
}

#[cfg(test)]
mod tests {
    //! Java-cited (Decision 15). In M1 the only card through this effect is a fresh Slimed copy
    //! whose attributes are already its base ones, and the draw's `applyPowers` has already
    //! recomputed the hand, so the jar cannot see the soul land: a completion that does nothing
    //! is lockstep-clean (TB review, 1000 stress combats over the slime keys). The completion
    //! (J:vfx/cardManip/ShowCardAndAddToDiscardEffect.java:82-91, `souls.discard(card, true)`)
    //! and the soul's arrival (J:cards/Soul.java:202-235: `clearPowers`, `teleportToDiscardPile`,
    //! then `hand.applyPowers()` in COMBAT) are pinned here on stale attributes, and the
    //! constructor's MasterRealityPower test (:43-45) on a card that is neither a Curse nor a
    //! Status. The expected hand is the engine's own `applyPowers`: these tests pin which calls
    //! run and in which order, never a number.

    use super::*;
    use crate::cards::{Card, abstract_card, card_group};
    use crate::generated::enums::RoomPhase;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// The Cultist starter at its first decision: a drawn hand of five, no powers.
    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        assert_eq!(g.player.hand.len(), 5);
        g
    }

    /// Attributes that neither `clearPowers` nor `applyPowers` would leave as they are.
    fn make_stale(c: &mut Card) {
        c.cost_for_turn = c.cost + 1;
        c.is_cost_modified_for_turn = true;
        c.damage = c.base_damage + 7;
        c.is_damage_modified = true;
        c.block = c.base_block + 7;
        c.is_block_modified = true;
        c.magic = c.base_magic + 7;
        c.is_magic_modified = true;
    }

    /// `clearPowers()` (J:cards/AbstractCard.java:3076-3079 → `resetAttributes`) ran on `c`.
    fn assert_cleared(c: &Card) {
        assert_eq!(
            (c.cost_for_turn, c.damage, c.block, c.magic),
            (c.cost, c.base_damage, c.base_block, c.base_magic)
        );
        assert!(
            !c.is_cost_modified_for_turn
                && !c.is_damage_modified
                && !c.is_block_modified
                && !c.is_magic_modified
        );
    }

    /// A stale Strike through the one-argument constructor: in the discard pile, and a stale
    /// hand. The completion resets the Strike (`clearPowers`; it is not in the hand, so
    /// `hand.applyPowers` leaves it) and recomputes every hand card.
    #[test]
    fn completion_clears_the_card_then_reapplies_the_hand() {
        let mut g = game();
        let tmpl = abstract_card::make_copy(CardId::StrikeR, &mut g.ids);
        let card = g.cards.push(tmpl);
        let e = new(&mut g, card);
        assert_eq!(e, Effect::ShowCardAndAddToDiscard { card });
        make_stale(&mut g.cards[card]);
        for i in 0..g.player.hand.len() {
            let h = g.player.hand[i];
            make_stale(&mut g.cards[h]);
        }
        let mut want = g.clone();
        card_group::apply_powers_hand(&mut want);
        complete(&mut g, card);
        assert_cleared(&g.cards[card]);
        assert_eq!(
            g.player.discard.last(),
            Some(&card),
            "visualOnly: no insert"
        );
        assert_eq!(g.player.discard.len(), want.player.discard.len());
        for &h in &g.player.hand {
            let stale = {
                let mut c = g.cards[h].clone();
                make_stale(&mut c);
                c
            };
            assert_eq!(g.cards[h], want.cards[h], "{:?}", g.cards[h].id);
            assert_ne!(
                (g.cards[h].damage, g.cards[h].block),
                (stale.damage, stale.block),
                "{:?} still stale",
                g.cards[h].id
            );
        }
    }

    /// The card is in the hand when the soul lands (reshuffled and drawn in the same step: the
    /// `DiscardSoulHitsHandCard` state). `clearPowers` comes first, then `hand.applyPowers`, so
    /// the card ends with the applied attributes, not the reset ones.
    #[test]
    fn completion_on_a_card_in_the_hand_clears_before_applying() {
        let mut g = game();
        let tmpl = abstract_card::make_copy(CardId::StrikeR, &mut g.ids);
        let card = g.cards.push(tmpl);
        let _ = new(&mut g, card);
        let top = g.player.discard.pop();
        assert_eq!(top, Some(card));
        g.player.hand.push(card);
        make_stale(&mut g.cards[card]);
        let mut want = g.clone();
        abstract_card::clear_powers(&mut want.cards[card]);
        abstract_card::on_move_to_discard(&mut want, card);
        card_group::apply_powers_hand(&mut want);
        let mut reversed = g.clone();
        card_group::apply_powers_hand(&mut reversed);
        abstract_card::clear_powers(&mut reversed.cards[card]);
        assert_ne!(
            want.cards[card], reversed.cards[card],
            "the order must be observable here"
        );
        complete(&mut g, card);
        assert_eq!(g.cards, want.cards);
        assert_eq!(g.player.discard, want.player.discard);
    }

    /// Outside COMBAT the soul clears the card but does not re-apply the hand (Soul.java:232-234).
    #[test]
    fn completion_outside_combat_leaves_the_hand() {
        let mut g = game();
        let tmpl = abstract_card::make_copy(CardId::StrikeR, &mut g.ids);
        let card = g.cards.push(tmpl);
        let _ = new(&mut g, card);
        make_stale(&mut g.cards[card]);
        for i in 0..g.player.hand.len() {
            let h = g.player.hand[i];
            make_stale(&mut g.cards[h]);
        }
        g.room.phase = RoomPhase::Complete;
        let before = g.clone();
        complete(&mut g, card);
        assert_cleared(&g.cards[card]);
        for &h in &g.player.hand {
            assert_eq!(g.cards[h], before.cards[h], "{:?}", g.cards[h].id);
        }
    }

    /// :43-47: a card that is neither a Curse nor a Status is upgraded only under
    /// MasterRealityPower, which an Ironclad never has: no stop, no upgrade, and the card goes on
    /// top of the discard pile.
    #[test]
    fn constructor_without_master_reality_leaves_an_attack_as_it_is() {
        let mut g = game();
        for id in [CardId::StrikeR, CardId::Slimed] {
            let tmpl = abstract_card::make_copy(id, &mut g.ids);
            let card = g.cards.push(tmpl);
            let before = g.cards[card].clone();
            let e = new(&mut g, card);
            assert_eq!(e, Effect::ShowCardAndAddToDiscard { card });
            assert_eq!(g.error, None, "{id:?}");
            assert_eq!(g.cards[card], before, "{id:?}");
            assert_eq!(g.player.discard.last(), Some(&card));
        }
    }

    /// The effect holds its card until it completes (the field `card`, :15; DESIGN §2.2):
    /// `Effect::card` names it, so the canonical dump's traversal and the location/holder
    /// invariant see the card while the effect is pending, whatever pile it is in. Awaiting
    /// lockstep at M2: in M1 the card is always in the discard pile or the hand while the
    /// effect is pending, so the jar cannot see the holder; M2's three-argument form (:18-34)
    /// holds a stat-equivalent copy that no pile holds.
    #[test]
    fn the_effect_holds_its_card_while_pending() {
        let mut g = game();
        let tmpl = abstract_card::make_copy(CardId::Slimed, &mut g.ids);
        let card = g.cards.push(tmpl);
        let e = new(&mut g, card);
        assert_eq!(g.player.discard.pop(), Some(card));
        crate::vfx::add_to_effect_list(&mut g, e);
        assert_eq!(e.card(), Some(card));
        assert!(g.fx.list.iter().any(|f| f.card() == Some(card)));
    }
}
