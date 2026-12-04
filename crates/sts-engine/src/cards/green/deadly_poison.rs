//! Java: com/megacrit/cardcrawl/cards/green/DeadlyPoison.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::poison_power;

/// `DeadlyPoison`.
pub struct DeadlyPoison;

/// The generated id the class registers under (`CardId::DeadlyPoison`).
pub const ID: CardId = CardId::DeadlyPoison;

// `new DeadlyPoison()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DeadlyPoison {
    /// Everything it creates (ApplyPowerAction, PoisonPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35): `ApplyPowerAction(m, p, new PoisonPower(m, p, magicNumber),
    /// magicNumber, POISON)` (the attack effect is cosmetic).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        let owner = target.expect("Deadly Poison targets an enemy");
        let pw = poison_power::new(owner, Creature::Player, magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
