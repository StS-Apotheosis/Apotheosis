//! Java: com/megacrit/cardcrawl/cards/green/Choke.java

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
use crate::powers::choke_power;

/// `Choke`.
pub struct Choke;

/// The generated id the class registers under (`CardId::Choke`).
pub const ID: CardId = CardId::Choke;

// `new Choke()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Choke {
    /// Everything it creates (DamageAction, ApplyPowerAction, ChokePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // :37
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38, `new ChokePower(m, this.magicNumber)`
        let magic = g.cards[c].magic;
        let owner = target.expect("Choke targets an enemy");
        let cp = choke_power::new(owner, magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), cp, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
