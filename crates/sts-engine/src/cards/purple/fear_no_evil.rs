//! Java: com/megacrit/cardcrawl/cards/purple/FearNoEvil.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::fear_no_evil_action::FearNoEvilAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FearNoEvil`.
pub struct FearNoEvil;

/// The generated id the class registers under (`CardId::FearNoEvil`).
pub const ID: CardId = CardId::FearNoEvil;

// `new FearNoEvil()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FearNoEvil {
    /// Everything it creates (FearNoEvilAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = FearNoEvilAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::FearNoEvil(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
