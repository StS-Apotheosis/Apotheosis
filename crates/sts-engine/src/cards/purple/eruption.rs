//! Java: com/megacrit/cardcrawl/cards/purple/Eruption.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `Eruption`.
pub struct Eruption;

/// The generated id the class registers under (`CardId::Eruption`).
pub const ID: CardId = CardId::Eruption;

// `new Eruption()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Eruption {
    /// Everything it creates (DamageAction, ChangeStanceAction, WrathStance) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36): the hit, then Wrath, both at the bottom.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let a = ChangeStanceAction::new(StanceId::Wrath);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
