//! Java: com/megacrit/cardcrawl/cards/purple/WreathOfFlame.java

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
use crate::powers::vigor_power;

/// `WreathOfFlame`.
pub struct WreathOfFlame;

/// The generated id the class registers under (`CardId::WreathOfFlame`).
pub const ID: CardId = CardId::WreathOfFlame;

// `new WreathOfFlame()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WreathOfFlame {
    /// Everything it creates (VFXAction, ApplyPowerAction, VigorPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-43).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :36-40 VFXAction(p, FlameBarrierEffect, 0.1F under FAST_MODE, else 0.5F): one queue
        // slot either way
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let v = vigor_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, v, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
