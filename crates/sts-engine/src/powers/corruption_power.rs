//! Java: com/megacrit/cardcrawl/powers/CorruptionPower.java
//!
//! Its other effects are core sites: the skills' combat cost when the power is applied
//! (J:actions/common/ApplyPowerAction.java:49-73) and on every `onCardDrawOrDiscard`
//! (J:characters/AbstractPlayer.java:1539-1545), and no energy for a skill
//! (J:characters/AbstractPlayer.java:1575).

use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `CorruptionPower`.
pub struct CorruptionPower;

/// The generated id the class registers under (`PowerId::Corruption`).
pub const ID: PowerId = PowerId::Corruption;

/// `new CorruptionPower(owner)` (:15-22).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    // description, loadRegion: text and images only
    p
}

impl PowerClass for CorruptionPower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onCardDraw(card)` (:30-34).
    fn on_card_draw(g: &mut Game, _p: PowerRef, card: CardRef) {
        if g.cards[card].card_type() == CardType::Skill {
            abstract_card::set_cost_for_turn(&mut g.cards[card], -9);
        }
    }

    /// `onUseCard(card, action)` (:37-42).
    fn on_use_card(g: &mut Game, _p: PowerRef, card: CardRef, action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Skill {
            // flash: cosmetic
            action.exhaust_card = true;
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
