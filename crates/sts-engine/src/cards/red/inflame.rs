//! Java: com/megacrit/cardcrawl/cards/red/Inflame.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::strength_power;

/// `Inflame`.
pub struct Inflame;

/// The generated id the class registers under (`CardId::Inflame`).
pub const ID: CardId = CardId::Inflame;

// `new Inflame()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Inflame {
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // VFXAction(p, new InflameEffect(p), 1.0F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let power = strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:40-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
