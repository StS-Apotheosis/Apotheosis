//! Java: com/megacrit/cardcrawl/cards/red/Immolate.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Immolate`.
pub struct Immolate;

/// The generated id the class registers under (`CardId::Immolate`).
pub const ID: CardId = CardId::Immolate;

// `new Immolate()` (:17-32): the constructor's values come from the jar dump (`CardDef`);
// `cardsToPreview = new Burn()` is display only (not dumped, no RNG).

impl CardClass for Immolate {
    /// Everything it creates (DamageAllEnemiesAction, MakeTempCardInDiscardAction, Burn) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38): `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just
    /// computed (the multi-damage branch); the Burn is a template only the action holds.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        // AttackEffect.FIRE: cosmetic
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            card.damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
        let tmpl = abstract_card::make_copy(CardId::Burn, &mut g.ids);
        let tmpl = g.cards.push(tmpl);
        let a = MakeTempCardInDiscardAction::new(tmpl, 1);
        add_to_bottom(g, Action::MakeTempCardInDiscard(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 7);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
