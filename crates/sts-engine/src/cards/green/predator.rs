//! Java: com/megacrit/cardcrawl/cards/green/Predator.java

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
use crate::powers::draw_card_next_turn_power;

/// `Predator`.
pub struct Predator;

/// The generated id the class registers under (`CardId::Predator`).
pub const ID: CardId = CardId::Predator;

// `new Predator()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Predator {
    /// Everything it creates (DamageAction, DrawCardNextTurnPower through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // :35
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :36
        let pw = draw_card_next_turn_power::new(Creature::Player, 2);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, 2);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
