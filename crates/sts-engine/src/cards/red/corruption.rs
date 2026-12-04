//! Java: com/megacrit/cardcrawl/cards/red/Corruption.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::MonRef;
use crate::powers::corruption_power;

/// `Corruption`.
pub struct Corruption;

/// The generated id the class registers under (`CardId::Corruption`).
pub const ID: CardId = CardId::Corruption;

// `new Corruption()` (:21-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Corruption {
    const PORTED: bool = true;

    /// `use(p, m)` (:38-56): four `VFXAction`s around an `SFXAction`, then the power if the
    /// player has none yet (the three-argument `ApplyPowerAction`: its own `amount`, -1).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // VerticalAuraEffect (BLACK)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // "ATTACK_FIRE"
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // VerticalAuraEffect (PURPLE, CYAN), BorderLongFlashEffect (MAGENTA)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :44-51: the first "Corruption" in `p.powers`.
        let power_exists = has_power(g, Creature::Player, PowerId::Corruption);
        if !power_exists {
            let power = corruption_power::new(Creature::Player);
            let amount = power.amount;
            let a = ApplyPowerAction::new(
                g,
                Some(Creature::Player),
                Some(Creature::Player),
                power,
                amount,
            );
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `upgrade()` (:59-64).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:67-69): the constructor (`new`)
}
