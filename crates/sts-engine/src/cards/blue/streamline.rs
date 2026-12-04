//! Java: com/megacrit/cardcrawl/cards/blue/Streamline.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::reduce_cost_action::ReduceCostAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Streamline`.
pub struct Streamline;

/// The generated id the class registers under (`CardId::Streamline`).
pub const ID: CardId = CardId::Streamline;

// `new Streamline()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Streamline {
    /// Everything it creates (DamageAction, ReduceCostAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic, uuid) = {
            let card = &g.cards[c];
            (
                card.damage,
                card.damage_type_for_turn,
                card.magic,
                card.uuid,
            )
        };
        // AttackEffect.SLASH_DIAGONAL: cosmetic
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        add_to_bottom(g, Action::ReduceCost(ReduceCostAction::new_2(uuid, magic)));
    }

    /// `upgrade()` (:41-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
            // initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
