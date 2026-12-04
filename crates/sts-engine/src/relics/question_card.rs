//! Java: com/megacrit/cardcrawl/relics/QuestionCard.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `QuestionCard`.
pub struct QuestionCard;

/// The generated id the class registers under (`RelicId::QuestionCard`).
pub const ID: RelicId = RelicId::QuestionCard;

// `new QuestionCard()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for QuestionCard {
    /// Every override is ported (`canSpawn`, `changeNumberOfCardsInReward`). Flipped with
    /// track E's out-of-combat relic batch (`@implemented` grows).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:20-22): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    /// `changeNumberOfCardsInReward(numberOfCards)` (:25-27): one card more (`CARDS_ADDED`).
    fn change_number_of_cards_in_reward(_g: &mut Game, _i: usize, number_of_cards: i32) -> i32 {
        number_of_cards.wrapping_add(1)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:30-32): the constructor (`new`)
}
