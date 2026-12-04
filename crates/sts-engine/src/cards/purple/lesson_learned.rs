//! Java: com/megacrit/cardcrawl/cards/purple/LessonLearned.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::lesson_learned_action::LessonLearnedAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `LessonLearned`.
pub struct LessonLearned;

/// The generated id the class registers under (`CardId::LessonLearned`).
pub const ID: CardId = CardId::LessonLearned;

// `new LessonLearned()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for LessonLearned {
    /// Ported in full (the patch of wave unit W-t29-31, landed by S10b's leaf unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        // :34
        let a = LessonLearnedAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::LessonLearned(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card); // :40
            abstract_card::upgrade_damage(card, 3); // :41
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
