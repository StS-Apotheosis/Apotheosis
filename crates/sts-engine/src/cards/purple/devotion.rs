//! Java: com/megacrit/cardcrawl/cards/purple/Devotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::devotion_power;

/// `Devotion`.
pub struct Devotion;

/// The generated id the class registers under (`CardId::Devotion`).
pub const ID: CardId = CardId::Devotion;

// `new Devotion()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Devotion {
    /// Everything it creates (SFXAction, VFXAction, ApplyPowerAction, DevotionPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-46).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :39-44 `doop` (0.8F, or 0.0F in FAST_MODE) is the VFXAction's own time: a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let power = devotion_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:60-65).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
    //   initializeDescription (:54-57): text
}
