//! Java: com/megacrit/cardcrawl/cards/green/AllOutAttack.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `AllOutAttack`.
pub struct AllOutAttack;

/// The generated id the class registers under (`CardId::AllOutAttack`).
pub const ID: CardId = CardId::AllOutAttack;

// `new AllOutAttack()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for AllOutAttack {
    /// Everything it creates (DamageAllEnemiesAction, DiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :34: `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just computed
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let ty = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, ty, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
        // :35 `new DiscardAction(p, p, 1, true)`: random, `endTurn = false` (:22-24)
        let a = DiscardAction::new(Creature::Player, Some(Creature::Player), 1, true, false);
        add_to_bottom(g, Action::Discard(a));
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
