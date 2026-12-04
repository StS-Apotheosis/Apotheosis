//! Java: com/megacrit/cardcrawl/cards/blue/Strike_Blue.java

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

/// `Strike_Blue`.
pub struct StrikeBlue;

/// The generated id the class registers under (`CardId::StrikeB`).
pub const ID: CardId = CardId::StrikeB;

// `new Strike_Blue()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for StrikeBlue {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:37-53).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // The non-debug branch (:48): `Settings.isDebug` is off.
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:56-61).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:64-66): the constructor (`new`)
}
