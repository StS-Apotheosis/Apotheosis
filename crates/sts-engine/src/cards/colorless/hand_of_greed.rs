//! Java: com/megacrit/cardcrawl/cards/colorless/HandOfGreed.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::greed_action::GreedAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `HandOfGreed`.
pub struct HandOfGreed;

/// The generated id the class registers under (`CardId::HandOfGreed`).
pub const ID: CardId = CardId::HandOfGreed;

// `new HandOfGreed()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for HandOfGreed {
    /// Ported in full (M3 track X): everything it creates (GreedAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35): `GreedAction(m, DamageInfo(p, damage, damageTypeForTurn),
    /// magicNumber)`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = GreedAction::new(m.map(Creature::Monster), info, card.magic);
        add_to_bottom(g, Action::Greed(a));
    }

    /// `upgrade()` (:38-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
            abstract_card::upgrade_magic_number(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
