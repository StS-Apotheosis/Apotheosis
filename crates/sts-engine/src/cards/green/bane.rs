//! Java: com/megacrit/cardcrawl/cards/green/Bane.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::bane_action::BaneAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Bane`.
pub struct Bane;

/// The generated id the class registers under (`CardId::Bane`).
pub const ID: CardId = CardId::Bane;

// `new Bane()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Bane {
    /// Everything it creates (DamageAction, BaneAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let target = m.map(Creature::Monster);
        // :34, SLASH_HORIZONTAL: cosmetic.
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :35, a second `DamageInfo` object of its own.
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        add_to_bottom(g, Action::Bane(BaneAction::new(target, info)));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
