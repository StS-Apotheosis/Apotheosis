//! Java: com/megacrit/cardcrawl/cards/purple/Blasphemy.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;
use crate::powers::end_turn_death_power;

/// `Blasphemy`.
pub struct Blasphemy;

/// The generated id the class registers under (`CardId::Blasphemy`).
pub const ID: CardId = CardId::Blasphemy;

// `new Blasphemy()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Blasphemy {
    /// Everything it creates (ChangeStanceAction, DivinityStance, ApplyPowerAction, EndTurnDeathPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :33
        add_to_bottom(
            g,
            Action::ChangeStance(ChangeStanceAction::new(StanceId::Divinity)),
        );
        // :34 the three-argument form: `stackAmount` is the power's amount (-1)
        let p = Some(Creature::Player);
        let power = end_turn_death_power::new(Creature::Player);
        let amount = power.amount;
        let a = ApplyPowerAction::new(g, p, p, power, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.self_retain = true; // :41
            // rawDescription / initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
