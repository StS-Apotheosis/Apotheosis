//! Java: com/megacrit/cardcrawl/cards/purple/Fasting.java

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
use crate::powers::{dexterity_power, energy_down_power, strength_power};

/// `Fasting`.
pub struct Fasting;

/// The generated id the class registers under (`CardId::Fasting2`).
pub const ID: CardId = CardId::Fasting2;

// `new Fasting()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Fasting {
    /// Everything it creates (ApplyPowerAction, StrengthPower, DexterityPower, EnergyDownPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-45).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let me = Some(Creature::Player);
        // :38-40 `if (p != null)` VFXAction(FastingEffect): the player is never null
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let power = strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, me, me, power, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let power = dexterity_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, me, me, power, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let power = energy_down_power::new(Creature::Player, 1, true);
        let a = ApplyPowerAction::new(g, me, me, power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:53-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
