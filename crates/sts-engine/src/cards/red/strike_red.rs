//! Java: com/megacrit/cardcrawl/cards/red/Strike_Red.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `StrikeRed`.
pub struct StrikeRed;

/// The generated id the class registers under (`CardId::StrikeR`).
pub const ID: CardId = CardId::StrikeR;

impl CardClass for StrikeRed {
    /// Ported in full (M0).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-45), the non-debug branch.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:47-53).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }
}
