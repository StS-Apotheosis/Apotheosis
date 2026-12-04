//! Java: com/megacrit/cardcrawl/cards/red/Reaper.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::vampire_damage_all_enemies_action::VampireDamageAllEnemiesAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Reaper`.
pub struct Reaper;

/// The generated id the class registers under (`CardId::Reaper`).
pub const ID: CardId = CardId::Reaper;

// `new Reaper()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Reaper {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // VFXAction(ReaperEffect)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy(
            g.cards[c]
                .multi_damage
                .expect("useCard's calculateCardDamage made multiDamage"),
        );
        let a = VampireDamageAllEnemiesAction::new(
            g,
            Some(Creature::Player),
            md,
            g.cards[c].damage_type_for_turn,
        );
        add_to_bottom(g, Action::VampireDamageAllEnemies(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
