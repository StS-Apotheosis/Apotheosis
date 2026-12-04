//! Java: com/megacrit/cardcrawl/cards/blue/Melter.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::remove_all_block_action::RemoveAllBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Melter`.
pub struct Melter;

/// The generated id the class registers under (`CardId::Melter`).
pub const ID: CardId = CardId::Melter;

// `new Melter()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Melter {
    /// Everything it creates (RemoveAllBlockAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let m = m.map(Creature::Monster);
        // :34
        let a = RemoveAllBlockAction::new(m, Some(Creature::Player));
        add_to_bottom(g, Action::RemoveAllBlock(a));
        // :35, attackEffect FIRE: cosmetic.
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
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
