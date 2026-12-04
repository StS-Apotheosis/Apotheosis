//! Java: com/megacrit/cardcrawl/cards/purple/MasterReality.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::master_reality_power;

/// `MasterReality`.
pub struct MasterReality;

/// The generated id the class registers under (`CardId::MasterReality`).
pub const ID: CardId = CardId::MasterReality;

// `new MasterReality()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MasterReality {
    /// Everything it creates (ApplyPowerAction, MasterRealityPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // `new ApplyPowerAction(p, p, power)`: the stack amount is the power's `amount` (:88-90).
        let p = Some(Creature::Player);
        let pw = master_reality_power::new(Creature::Player);
        let amount = pw.amount;
        let a = ApplyPowerAction::new(g, p, p, pw, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
