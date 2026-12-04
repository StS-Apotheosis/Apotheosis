//! Java: com/megacrit/cardcrawl/cards/purple/FollowUp.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::follow_up_leaf_action::FollowUpAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FollowUp`.
pub struct FollowUp;

/// The generated id the class registers under (`CardId::FollowUp`).
pub const ID: CardId = CardId::FollowUp;

// `new FollowUp()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FollowUp {
    /// Everything it creates (DamageAction, FollowUpAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        add_to_bottom(g, Action::FollowUp(FollowUpAction::new()));
    }

    /// `upgrade()` (:51-56).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:40-48): card glow (rendering)
    //   makeCopy (:59-61): the constructor (`new`)
}
