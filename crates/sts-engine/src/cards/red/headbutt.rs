//! Java: com/megacrit/cardcrawl/cards/red/Headbutt.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::discard_pile_to_top_of_deck_action::DiscardPileToTopOfDeckAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Headbutt`.
pub struct Headbutt;

/// The generated id the class registers under (`CardId::Headbutt`).
pub const ID: CardId = CardId::Headbutt;

// `new Headbutt()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Headbutt {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let a = DiscardPileToTopOfDeckAction::new(Some(Creature::Player));
        add_to_bottom(g, Action::DiscardPileToTopOfDeck(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
