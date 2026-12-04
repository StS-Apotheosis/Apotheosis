//! Java: com/megacrit/cardcrawl/cards/red/Berserk.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{berserk_power, vulnerable_power};

/// `Berserk`.
pub struct Berserk;

/// The generated id the class registers under (`CardId::Berserk`).
pub const ID: CardId = CardId::Berserk;

// `new Berserk()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Berserk {
    /// Everything it creates (ApplyPowerAction, VulnerablePower, BerserkPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36): Vulnerable on the player (not monster-sourced), then Berserk.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Creature::Player;
        let magic = g.cards[c].magic;
        let v = vulnerable_power::new(g, p, magic, false);
        let a = ApplyPowerAction::new(g, Some(p), Some(p), v, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let b = berserk_power::new(p, 1);
        let a = ApplyPowerAction::new(g, Some(p), Some(p), b, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, -1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
