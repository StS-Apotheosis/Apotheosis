//! Java: com/megacrit/cardcrawl/cards/colorless/SwiftStrike.java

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

/// `SwiftStrike`.
pub struct SwiftStrike;

/// The generated id the class registers under (`CardId::SwiftStrike`).
pub const ID: CardId = CardId::SwiftStrike;

// `new SwiftStrike()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SwiftStrike {
    /// Ported in full (M3 track X): everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35): the attack effect is cosmetic.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
