//! Java: com/megacrit/cardcrawl/cards/purple/Conclude.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::watcher::press_end_turn_button_action::PressEndTurnButtonAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Conclude`.
pub struct Conclude;

/// The generated id the class registers under (`CardId::Conclude`).
pub const ID: CardId = CardId::Conclude;

// `new Conclude()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Conclude {
    /// Everything it creates (SFXAction, VFXAction, DamageAllEnemiesAction,
    /// PressEndTurnButtonAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-41).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // VFXAction(p, CleaveEffect, 0.1F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let dt = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, dt, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
        // :40
        add_to_bottom(
            g,
            Action::PressEndTurnButton(PressEndTurnButtonAction::new()),
        );
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
