//! Java: com/megacrit/cardcrawl/cards/purple/SandsOfTime.java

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

/// `SandsOfTime`.
pub struct SandsOfTime;

/// The generated id the class registers under (`CardId::SandsOfTime`).
pub const ID: CardId = CardId::SandsOfTime;

// `new SandsOfTime()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SandsOfTime {
    /// Everything it creates (ReduceCostAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `onRetained()` (:34-36).
    fn on_retained(g: &mut Game, c: CardRef) {
        add_to_bottom(g, Action::ReduceCost(ReduceCostAction::new(c)));
    }

    /// `use(p, m)` (:39-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // AttackEffect.SMASH: cosmetic
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 6);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
