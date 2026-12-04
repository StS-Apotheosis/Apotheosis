//! Java: com/megacrit/cardcrawl/cards/blue/AllForOne.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::defect::all_cost_to_hand_action::AllCostToHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `AllForOne`.
pub struct AllForOne;

/// The generated id the class registers under (`CardId::AllForOne`).
pub const ID: CardId = CardId::AllForOne;

// `new AllForOne()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for AllForOne {
    /// Everything it creates (the DamageAction, AllCostToHandAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // :34, BLUNT_HEAVY: an animation.
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :35
        add_to_bottom(g, Action::AllCostToHand(AllCostToHandAction::new(0)));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_damage(card, 4);
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
