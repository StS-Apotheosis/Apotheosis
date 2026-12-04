//! Java: com/megacrit/cardcrawl/cards/blue/Consume.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::defect::decrease_max_orb_action::DecreaseMaxOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::focus_power;

/// `Consume`.
pub struct Consume;

/// The generated id the class registers under (`CardId::Consume`).
pub const ID: CardId = CardId::Consume;

// `new Consume()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Consume {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = focus_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(g, Action::DecreaseMaxOrb(DecreaseMaxOrbAction::new(1)));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
