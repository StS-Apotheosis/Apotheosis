//! Java: com/megacrit/cardcrawl/cards/green/CorpseExplosion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{corpse_explosion_power, poison_power};

/// `CorpseExplosion`.
pub struct CorpseExplosion;

/// The generated id the class registers under (`CardId::CorpseExplosion`).
pub const ID: CardId = CardId::CorpseExplosion;

// `new CorpseExplosion()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CorpseExplosion {
    /// Everything it creates (ApplyPowerAction, PoisonPower, CorpseExplosionPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37): `ApplyPowerAction(m, p, new PoisonPower(m, p, magicNumber),
    /// magicNumber, POISON)`, then `ApplyPowerAction(m, p, new CorpseExplosionPower(m), 1,
    /// POISON)`, both at the bottom (the attack effect is cosmetic).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        let owner = target.expect("Corpse Explosion targets an enemy");
        let pw = poison_power::new(owner, Creature::Player, magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let pw = corpse_explosion_power::new(owner);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), pw, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
