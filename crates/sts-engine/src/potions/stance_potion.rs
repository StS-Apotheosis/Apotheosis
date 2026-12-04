//! Java: com/megacrit/cardcrawl/potions/StancePotion.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::choose_one_action::ChooseOneAction;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, PotionId};
use crate::potions::PotionClass;

/// `StancePotion`.
pub struct StancePotion;

/// The generated id the class registers under (`PotionId::StancePotion`).
pub const ID: PotionId = PotionId::StancePotion;

// `new StancePotion()` (:21-30): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for StancePotion {
    /// Everything it creates (ChooseOneAction, ChooseWrath, ChooseCalm) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-39).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        // InputHelper.moveCursorToNeutralPosition(): input
        // `stanceChoices`: new ChooseWrath(), new ChooseCalm(), in that order; cards in no pile,
        // held by the action.
        let mut choices = Vec::with_capacity(2);
        for id in [CardId::Wrath, CardId::Calm] {
            let card = abstract_card::new_card(g, id);
            choices.push(g.cards.push(card));
        }
        add_to_bottom(g, Action::ChooseOne(ChooseOneAction::new(choices)));
    }

    // Overrides with no logic to port:
    //   getPotency (:42-44): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:47-49): the constructor (`new`)
}
