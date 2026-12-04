//! Java: com/megacrit/cardcrawl/powers/ConfusionPower.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};
use crate::{rng, site};

/// `ConfusionPower`.
pub struct ConfusionPower;

/// The generated id the class registers under (`PowerId::Confusion`).
pub const ID: PowerId = PowerId::Confusion;

/// `new ConfusionPower(owner)` (:15-23): a DEBUFF of priority 0; `amount` keeps the
/// `AbstractPower` default -1.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p.priority = 0;
    p
}

impl PowerClass for ConfusionPower {
    /// It creates nothing.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onCardDraw(card)` (:31-42): a drawn card with a cost (not X, not unplayable) gets a
    /// random cost 0-3 from `cardRandomRng` (one draw per such card, also when the cost does
    /// not change) and loses `freeToPlayOnce`.
    fn on_card_draw(g: &mut Game, _p: PowerRef, card: CardRef) {
        if g.cards[card].cost >= 0 {
            let new_cost = rng!(
                g,
                CardRandomRng.random(3),
                site!("ConfusionPower#onCardDraw")
            );
            g.tally.note_random_cost(new_cost, 1); // not Java: game::Tally
            let c = &mut g.cards[card];
            if c.cost != new_cost {
                c.cost = new_cost;
                c.cost_for_turn = c.cost;
                c.is_cost_modified = true;
            }
            c.free_to_play_once = false;
        }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:26-28): sound
    //   updateDescription (:45-47): text
}
