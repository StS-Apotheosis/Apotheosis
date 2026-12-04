//! Java: com/megacrit/cardcrawl/cards/purple/FlurryOfBlows.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::discard_to_hand_action::DiscardToHandAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FlurryOfBlows`.
pub struct FlurryOfBlows;

/// The generated id the class registers under (`CardId::FlurryOfBlows`).
pub const ID: CardId = CardId::FlurryOfBlows;

// `new FlurryOfBlows()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FlurryOfBlows {
    /// Everything it creates (DamageAction, DiscardToHandAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `triggerExhaustedCardsOnStanceChange(newStance)` (:39-41): called for a card of the
    /// discard pile after every change of stance; its return to the hand at the bottom.
    fn trigger_exhausted_cards_on_stance_change(
        g: &mut Game,
        c: CardRef,
        _new_stance: crate::generated::ids::StanceId,
    ) {
        add_to_bottom(g, Action::DiscardToHand(DiscardToHandAction::new(c)));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
