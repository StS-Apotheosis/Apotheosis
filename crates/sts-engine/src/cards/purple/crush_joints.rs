//! Java: com/megacrit/cardcrawl/cards/purple/CrushJoints.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::crush_joints_action::CrushJointsAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CrushJoints`.
pub struct CrushJoints;

/// The generated id the class registers under (`CardId::CrushJoints`).
pub const ID: CardId = CardId::CrushJoints;

// `new CrushJoints()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CrushJoints {
    /// Everything it creates (DamageAction, CrushJointsAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38 the action is built after the damage, both at the bottom
        let a = CrushJointsAction::new(target, magic);
        add_to_bottom(g, Action::CrushJoints(a));
    }

    /// `upgrade()` (:53-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:42-50): card glow (rendering)
    //   makeCopy (:62-64): the constructor (`new`)
}
