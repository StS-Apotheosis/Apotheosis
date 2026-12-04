//! Java: com/megacrit/cardcrawl/cards/tempCards/Shiv.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::MonRef;

/// `Shiv`.
pub struct Shiv;

/// The generated id the class registers under (`CardId::Shiv`).
pub const ID: CardId = CardId::Shiv;

// `new Shiv()` (:19-38): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Shiv {
    /// Everything it creates (DamageAction) is ported; its constructor reads Accuracy (`on_construct`).
    const PORTED: bool = true;

    /// `new Shiv()` (:19-38): its reads of the game.
    fn on_construct(g: &Game, card: &mut Card) {
        // :30-34 `player != null && player.hasPower("Accuracy")`
        card.base_damage = match get_power(g, Creature::Player, PowerId::Accuracy) {
            Some(a) => 4 + g.powers[a].amount,
            None => 4,
        };
    }

    /// `use(p, m)` (:41-43).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:51-56).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
