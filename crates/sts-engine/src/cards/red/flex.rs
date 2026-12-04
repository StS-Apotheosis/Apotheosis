//! Java: com/megacrit/cardcrawl/cards/red/Flex.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{lose_strength_power, strength_power};

/// `Flex`.
pub struct Flex;

/// The generated id the class registers under (`CardId::Flex`).
pub const ID: CardId = CardId::Flex;

// `new Flex()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Flex {
    /// Everything it creates (ApplyPowerAction, StrengthPower, LoseStrengthPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let s = strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, s, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let l = lose_strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, l, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
