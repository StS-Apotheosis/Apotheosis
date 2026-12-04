//! Java: com/megacrit/cardcrawl/cards/green/PoisonedStab.java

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
use crate::powers::poison_power;

/// `PoisonedStab`.
pub struct PoisonedStab;

/// The generated id the class registers under (`CardId::PoisonedStab`).
pub const ID: CardId = CardId::PoisonedStab;

// `new PoisonedStab()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PoisonedStab {
    /// Everything it creates (DamageAction, Poison through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // :37
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        let owner = target.expect("Poisoned Stab targets an enemy");
        let pw = poison_power::new(owner, Creature::Player, magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), pw, magic);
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
