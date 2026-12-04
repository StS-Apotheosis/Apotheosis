//! Java: com/megacrit/cardcrawl/cards/red/Combust.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::combust_power;

/// `Combust`.
pub struct Combust;

/// The generated id the class registers under (`CardId::Combust`).
pub const ID: CardId = CardId::Combust;

// `new Combust()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Combust {
    /// Everything it creates (ApplyPowerAction, CombustPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `new CombustPower(p, 1, magicNumber)`, stacked by `magicNumber`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = combust_power::new(Creature::Player, 1, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
