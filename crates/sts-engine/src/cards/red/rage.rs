//! Java: com/megacrit/cardcrawl/cards/red/Rage.java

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
use crate::powers::rage_power;

/// `Rage`.
pub struct Rage;

/// The generated id the class registers under (`CardId::Rage`).
pub const ID: CardId = CardId::Rage;

// `new Rage()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Rage {
    /// Everything it creates (SFXAction, VFXAction, ApplyPowerAction, RagePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :38 VFXAction(p, ShockWaveEffect, 1.0F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let r = rage_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, r, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:43-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
