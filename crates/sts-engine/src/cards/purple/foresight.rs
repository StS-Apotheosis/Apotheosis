//! Java: com/megacrit/cardcrawl/cards/purple/Foresight.java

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
use crate::powers::foresight_power;

/// `Foresight`.
pub struct Foresight;

/// The generated id the class registers under (`CardId::Wireheading`).
pub const ID: CardId = CardId::Wireheading;

// `new Foresight()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Foresight {
    /// Everything it creates (VFXAction, ApplyPowerAction, ForesightPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :38 `p != null` always holds in a fight
        // :39 VFXAction(BorderFlashEffect), :40 VFXAction(GiantEyeEffect): queue slots
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let power = foresight_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, power, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
