//! Java: com/megacrit/cardcrawl/cards/blue/Reprogram.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{dexterity_power, focus_power, strength_power};

/// `Reprogram`.
pub struct Reprogram;

/// The generated id the class registers under (`CardId::Reprogram`).
pub const ID: CardId = CardId::Reprogram;

// `new Reprogram()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Reprogram {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:34-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // `-this.magicNumber`: a Java int negation.
        let neg = magic.wrapping_neg();
        let power = focus_power::new(Creature::Player, neg);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            neg,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        let power = strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        let power = dexterity_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:41-43): the constructor (`new`)
}
