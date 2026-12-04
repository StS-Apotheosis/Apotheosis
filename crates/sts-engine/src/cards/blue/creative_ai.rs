//! Java: com/megacrit/cardcrawl/cards/blue/CreativeAI.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::creative_ai_power;

/// `CreativeAI`.
pub struct CreativeAI;

/// The generated id the class registers under (`CardId::CreativeAI`).
pub const ID: CardId = CardId::CreativeAI;

// `new CreativeAI()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CreativeAI {
    /// Everything it creates (ApplyPowerAction, CreativeAIPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33, `new CreativeAIPower(p, this.magicNumber)`
        let magic = g.cards[c].magic;
        let pw = creative_ai_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
