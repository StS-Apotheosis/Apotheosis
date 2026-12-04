//! Java: com/megacrit/cardcrawl/cards/purple/DevaForm.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::deva_power;

/// `DevaForm`.
pub struct DevaForm;

/// The generated id the class registers under (`CardId::DevaForm`).
pub const ID: CardId = CardId::DevaForm;

// `new DevaForm()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DevaForm {
    /// Everything it creates (ApplyPowerAction, DevaPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let d = deva_power::new(Creature::Player);
        let a = ApplyPowerAction::new(g, p, p, d, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_ethereal = false;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
