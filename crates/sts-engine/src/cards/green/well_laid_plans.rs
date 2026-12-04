//! Java: com/megacrit/cardcrawl/cards/green/WellLaidPlans.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::retain_card_power;

/// `WellLaidPlans`.
pub struct WellLaidPlans;

/// The generated id the class registers under (`CardId::WellLaidPlans`).
pub const ID: CardId = CardId::WellLaidPlans;

// `new WellLaidPlans()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WellLaidPlans {
    /// Everything it creates (ApplyPowerAction, RetainCardPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let pw = retain_card_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
