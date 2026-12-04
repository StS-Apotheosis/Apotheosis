//! Java: com/megacrit/cardcrawl/cards/colorless/DramaticEntrance.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DramaticEntrance`.
pub struct DramaticEntrance;

/// The generated id the class registers under (`CardId::DramaticEntrance`).
pub const ID: CardId = CardId::DramaticEntrance;

// `new DramaticEntrance()` (:15-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DramaticEntrance {
    /// Ported in full (M3 track X): everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36): `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just
    /// computed (the multi-damage branch); the attack effect is cosmetic.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let dt = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, dt, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
