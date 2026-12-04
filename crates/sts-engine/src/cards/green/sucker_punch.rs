//! Java: com/megacrit/cardcrawl/cards/green/SuckerPunch.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::weak_power;

/// `SuckerPunch`.
pub struct SuckerPunch;

/// The generated id the class registers under (`CardId::SuckerPunch`).
pub const ID: CardId = CardId::SuckerPunch;

// `new SuckerPunch()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SuckerPunch {
    /// Everything it creates (DamageAction, ApplyPowerAction, WeakPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        // :37
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38, `new WeakPower(m, this.magicNumber, false)`
        let owner = target.expect("Sucker Punch targets an enemy");
        let w = weak_power::new(owner, magic, false);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), w, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:42-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
