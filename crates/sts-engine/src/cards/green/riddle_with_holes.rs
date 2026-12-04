//! Java: com/megacrit/cardcrawl/cards/green/RiddleWithHoles.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `RiddleWithHoles`.
pub struct RiddleWithHoles;

/// The generated id the class registers under (`CardId::RiddleWithHoles`).
pub const ID: CardId = CardId::RiddleWithHoles;

// `new RiddleWithHoles()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for RiddleWithHoles {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-36): five DamageActions at the bottom, one `DamageInfo` each.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        for _ in 0..5 {
            let info = DamageInfo::new(Some(Creature::Player), damage, dt);
            let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
