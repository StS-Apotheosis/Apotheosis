//! Java: com/megacrit/cardcrawl/cards/colorless/Trip.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardTarget;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::vulnerable_power;

/// `Trip`.
pub struct Trip;

/// The generated id the class registers under (`CardId::Trip`).
pub const ID: CardId = CardId::Trip;

// `new Trip()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Trip {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, VulnerablePower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-44): unupgraded, the target; upgraded, every monster of the room's list
    /// (an enhanced-for, dead or alive: the action skips a dead or escaped target). `isFast`
    /// changes nothing under FAST_MODE (`startingDuration` 0.1F either way), and the attack effect
    /// is cosmetic.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        if !g.cards[c].upgraded {
            let target = m.map(Creature::Monster);
            let owner = target.expect("Trip targets an enemy");
            let pw = vulnerable_power::new(g, owner, magic, false);
            let a = ApplyPowerAction::new(g, target, p, pw, magic);
            add_to_bottom(g, Action::ApplyPower(a));
        } else {
            let mut i = 0;
            while i < g.mons.list.len() {
                let cme_len = g.mons.list.len();
                let owner = Creature::Monster(g.mons.list[i].r);
                let pw = vulnerable_power::new(g, owner, magic, false);
                let a = ApplyPowerAction::new(g, Some(owner), p, pw, magic);
                add_to_bottom(g, Action::ApplyPower(a));
                i += 1;
                crate::cme_guard!(cme_len, g.mons.list.len(), i);
            }
        }
    }

    /// `upgrade()` (:52-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.target = CardTarget::AllEnemy;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
