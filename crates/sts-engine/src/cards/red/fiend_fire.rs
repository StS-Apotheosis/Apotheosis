//! Java: com/megacrit/cardcrawl/cards/red/FiendFire.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::fiend_fire_action::FiendFireAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FiendFire`.
pub struct FiendFire;

/// The generated id the class registers under (`CardId::FiendFire`).
pub const ID: CardId = CardId::FiendFire;

// `new FiendFire()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FiendFire {
    /// Everything it creates (FiendFireAction, its DamageActions and random ExhaustActions) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = FiendFireAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::FiendFire(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
