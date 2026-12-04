//! Java: com/megacrit/cardcrawl/cards/blue/Barrage.java

use crate::actions::Action;
use crate::actions::defect::barrage_action::BarrageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Barrage`.
pub struct Barrage;

/// The generated id the class registers under (`CardId::Barrage`).
pub const ID: CardId = CardId::Barrage;

// `new Barrage()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Barrage {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let info = DamageInfo::new(
            Some(Creature::Player),
            g.cards[c].damage,
            DamageType::Normal,
        );
        let a = BarrageAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::Barrage(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
