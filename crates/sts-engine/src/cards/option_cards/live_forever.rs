//! Java: com/megacrit/cardcrawl/cards/optionCards/LiveForever.java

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
use crate::powers::plated_armor_power;

/// `LiveForever`.
pub struct LiveForever;

/// The generated id the class registers under (`CardId::LiveForever`).
pub const ID: CardId = CardId::LiveForever;

// `new LiveForever()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for LiveForever {
    /// Everything it creates (VFXAction slots, ApplyPowerAction, PlatedArmorPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-39).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // this.onChoseThisOption()
        Self::on_chose_this_option(g, c);
    }

    /// `onChoseThisOption()` (:42-47).
    fn on_chose_this_option(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        // VFXAction(BorderFlashEffect), VFXAction(p, MiracleEffect, 1.0F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let pw = plated_armor_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:50-55).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:58-60): the constructor (`new`)
}
