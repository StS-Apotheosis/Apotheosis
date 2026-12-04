//! Java: com/megacrit/cardcrawl/relics/DeadBranch.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::helpers::card_library;
use crate::monsters::monster_group;
use crate::relics::RelicClass;

/// `DeadBranch`.
pub struct DeadBranch;

/// The generated id the class registers under (`RelicId::DeadBranch`).
pub const ID: RelicId = RelicId::DeadBranch;

// `new DeadBranch()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for DeadBranch {
    /// Everything it creates is ported: MakeTempCardInHandAction and its effects, and the
    /// generated card, whose class the pool draw checks (an unported pick ends the episode
    /// there, `abstract_dungeon::return_truly_random_card_in_combat`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onExhaust(card)` (:16-22): while a monster is not basically dead, a random card from the
    /// combat pools (`makeCopy()` of the pool's instance) into the hand. `flash()` is display;
    /// the `RelicAboveCreatureAction` is a cosmetic placeholder.
    fn on_exhaust(g: &mut Game, _i: usize, _card: CardRef) {
        if !monster_group::are_monsters_basically_dead(g) {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let Some(id) = abstract_dungeon::return_truly_random_card_in_combat(g, None) else {
                return;
            };
            let c = card_library::get_card_make_copy_in(g, id);
            let c = g.cards.push(c);
            let a = MakeTempCardInHandAction::new_centered(g, c, false);
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:25-27): text
    //   makeCopy (:30-32): the constructor (`new`)
}
