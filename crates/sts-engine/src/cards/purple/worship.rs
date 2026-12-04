//! Java: com/megacrit/cardcrawl/cards/purple/Worship.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::mantra_power;

/// `Worship`.
pub struct Worship;

/// The generated id the class registers under (`CardId::Worship`).
pub const ID: CardId = CardId::Worship;

// `new Worship()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Worship {
    /// Everything it creates (ApplyPowerAction, MantraPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35): the power object is built here, when the card is used (its constructor
    /// counts the mantra).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = mantra_power::new(g, Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-45): `selfRetain`; the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.self_retain = true;
        }
    }

    // Overrides with no logic to port:
    //   initializeDescription (:48-51): text
    //   makeCopy (:54-56): the constructor (`new`)
}
