//! Java: com/megacrit/cardcrawl/relics/LetterOpener.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::create_damage_matrix;
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType};
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `LetterOpener`.
pub struct LetterOpener;

/// The generated id the class registers under (`RelicId::LetterOpener`).
pub const ID: RelicId = RelicId::LetterOpener;

// `new LetterOpener()` (:15-17): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for LetterOpener {
    /// Everything it creates (RelicAboveCreatureAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:25-27): also at battle start (J:rooms/AbstractRoom.java:272).
    fn at_turn_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `onUseCard(card, action)` (:30-44): every third skill of a turn, 5 THORNS damage to
    /// every enemy (null source), at the bottom. `counter++` is a Java int increment.
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Skill {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_add(1);
            if r.counter % 3 == 0 {
                // flash: cosmetic
                r.counter = 0;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                let damage = create_damage_matrix(g, 5, true);
                // AttackEffect.SLASH_HEAVY: cosmetic
                let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, false);
                add_to_bottom(g, Action::DamageAllEnemies(a));
            }
        }
    }

    /// `onVictory()` (:47-49).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:52-54): the constructor (`new`)
}
