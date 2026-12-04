//! Java: com/megacrit/cardcrawl/cards/green/DieDieDie.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DieDieDie`.
pub struct DieDieDie;

/// The generated id the class registers under (`CardId::DieDieDie`).
pub const ID: CardId = CardId::DieDieDie;

// `new DieDieDie()` (:21-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DieDieDie {
    /// Everything it creates (DamageAllEnemiesAction) is ported. `exhaust` and `isMultiDamage` come from the dump.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :40 VFXAction(BorderLongFlashEffect), :41 VFXAction(DieDieDieEffect, 0.7F): queue slots
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :42 ShakeScreenAction
        add_to_bottom(g, Action::cosmetic(CosmeticClass::ShakeScreen));
        // :43, `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just computed
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let ty = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, ty, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
