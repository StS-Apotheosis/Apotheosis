//! Java: com/megacrit/cardcrawl/powers/ThousandCutsPower.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ThousandCutsPower`.
pub struct ThousandCutsPower;

/// The generated id the class registers under (`PowerId::ThousandCuts`).
pub const ID: PowerId = PowerId::ThousandCuts;

/// `new ThousandCutsPower(owner, amount)` (:21-28).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for ThousandCutsPower {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAfterCardPlayed(card)` (:31-45).
    fn on_after_card_played(g: &mut Game, p: PowerRef, _card: CardRef) {
        // flash: cosmetic
        // :33 SFXAction, :34-38 the VFXAction (FAST_MODE is pinned on: the one-argument form)
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :40-44: a pure THORNS matrix of `amount` over the room's monsters, built now; the
        // source is the owner and the action fast (`isFast = true`)
        let owner = g.powers[p].owner;
        let amount = g.powers[p].amount;
        let damage = create_damage_matrix(g, amount, true);
        let a = DamageAllEnemiesAction::new(Some(owner), Some(damage), DamageType::Thorns, true);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `stackPower(stackAmount)` (:48-51).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // :49 fontScale: cosmetic
        g.powers[p].amount += amount;
    }

    // Overrides with no logic to port:
    //   updateDescription (:54-56): text
}
