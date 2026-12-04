//! Java: com/megacrit/cardcrawl/powers/AccuracyPower.java

use crate::canonical::fields::NoFields;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `AccuracyPower`.
pub struct AccuracyPower;

/// The generated id the class registers under (`PowerId::Accuracy`).
pub const ID: PowerId = PowerId::Accuracy;

/// `new AccuracyPower(owner, amt)` (:15-23).
pub fn new(g: &mut Game, owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    // updateExistingShivs() (:68-77), on the power object before it is in the arena.
    update_existing_shivs(
        g,
        amt,
        &[Pile::Hand, Pile::Draw, Pile::Discard, Pile::Exhaust],
    );
    p
}

/// `updateExistingShivs()` (:44-77) with `amount`, over `piles` (`onDrawOrDiscard`, :80-90, is
/// the hand alone): every Shiv's `baseDamage` is 4 + amount, 6 + amount upgraded.
fn update_existing_shivs(g: &mut Game, amount: i32, piles: &[Pile]) {
    for &pile in piles {
        for i in 0..card_group::pile(g, pile).len() {
            let c = card_group::pile(g, pile)[i];
            if g.cards[c].id == CardId::Shiv {
                g.cards[c].base_damage = if !g.cards[c].upgraded {
                    4 + amount
                } else {
                    6 + amount
                };
            }
        }
    }
}

// Private helpers to port, in source order:
//   updateExistingShivs() (:37-77)

impl PowerClass for AccuracyPower {
    /// Creates nothing; writes the Shivs' damage.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:31-35).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: display
        g.powers[p].amount += amount;
        let a = g.powers[p].amount;
        update_existing_shivs(
            g,
            a,
            &[Pile::Hand, Pile::Draw, Pile::Discard, Pile::Exhaust],
        );
    }

    /// `onDrawOrDiscard()` (:80-90).
    fn on_draw_or_discard(g: &mut Game, p: PowerRef) {
        let a = g.powers[p].amount;
        update_existing_shivs(g, a, &[Pile::Hand]);
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
