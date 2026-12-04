//! Java: com/megacrit/cardcrawl/cards/red/Disarm.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::strength_power;

/// `Disarm`.
pub struct Disarm;

/// The generated id the class registers under (`CardId::Disarm`).
pub const ID: CardId = CardId::Disarm;

// `new Disarm()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Disarm {
    /// Everything it creates (ApplyPowerAction, StrengthPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        let owner = target.expect("Disarm targets an enemy");
        let s = strength_power::new(owner, -magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), s, -magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
