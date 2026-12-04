//! Java: com/megacrit/cardcrawl/cards/purple/EmptyFist.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::watcher::not_stance_check_action::NotStanceCheckAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `EmptyFist`.
pub struct EmptyFist;

/// The generated id the class registers under (`CardId::EmptyFist`).
pub const ID: CardId = CardId::EmptyFist;

// `new EmptyFist()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EmptyFist {
    /// Everything it creates (DamageAction, NotStanceCheckAction, ChangeStanceAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :39 VFXAction(EmptyStanceEffect, 0.1F): a placeholder, queued when the stance is not Neutral
        let a = NotStanceCheckAction::new(
            StanceId::Neutral.java_id(),
            Action::cosmetic(CosmeticClass::Vfx),
        );
        add_to_bottom(g, Action::NotStanceCheck(a));
        let a = ChangeStanceAction::new(StanceId::Neutral);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
