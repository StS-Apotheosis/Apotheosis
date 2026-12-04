//! Java: com/megacrit/cardcrawl/cards/red/Uppercut.java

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
use crate::powers::{vulnerable_power, weak_power};

/// `Uppercut`.
pub struct Uppercut;

/// The generated id the class registers under (`CardId::Uppercut`).
pub const ID: CardId = CardId::Uppercut;

// `new Uppercut()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Uppercut {
    /// Everything it creates (DamageAction, ApplyPowerAction, WeakPower, VulnerablePower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        let p = Some(Creature::Player);
        let info = DamageInfo::new(p, damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let owner = target.expect("Uppercut targets an enemy");
        let w = weak_power::new(owner, magic, false);
        let a = ApplyPowerAction::new(g, target, p, w, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let v = vulnerable_power::new(g, owner, magic, false);
        let a = ApplyPowerAction::new(g, target, p, v, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
