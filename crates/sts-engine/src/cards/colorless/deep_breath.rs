//! Java: com/megacrit/cardcrawl/cards/colorless/DeepBreath.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::empty_deck_shuffle_action::EmptyDeckShuffleAction;
use crate::actions::common::shuffle_action::ShuffleAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::card_group::Pile;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DeepBreath`.
pub struct DeepBreath;

/// The generated id the class registers under (`CardId::DeepBreath`).
pub const ID: CardId = CardId::DeepBreath;

// `new DeepBreath()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DeepBreath {
    /// Ported in full (M3 track X): everything it creates (EmptyDeckShuffleAction, ShuffleAction,
    /// DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-41): with a non-empty discard pile (read now), the discard pile shuffled
    /// into the draw pile, then the draw pile shuffled (`ShuffleAction(drawPile, false)`); then
    /// the draw.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if !g.player.discard.is_empty() {
            let a = EmptyDeckShuffleAction::new(g);
            add_to_bottom(g, Action::EmptyDeckShuffle(a));
            add_to_bottom(g, Action::Shuffle(ShuffleAction::new(Pile::Draw, false)));
        }
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:44-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
