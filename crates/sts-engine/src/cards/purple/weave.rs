//! Java: com/megacrit/cardcrawl/cards/purple/Weave.java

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

/// `Weave`.
pub struct Weave;

/// The generated id the class registers under (`CardId::Weave`).
pub const ID: CardId = CardId::Weave;

// `new Weave()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Weave {
    /// Everything it creates (DamageAction, DiscardToHandAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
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

    /// `triggerOnScry()` (:38-40): its return to the hand at the bottom. `ScryAction` calls
    /// this for a card of the discard pile on every one of its `update()` calls, so one scry
    /// queues several (three at the engine's tick for a Weave that lay there, two for one the
    /// scry discarded: `actions/utility/scry_action.rs`); the first to run moves the card.
    fn trigger_on_scry(g: &mut Game, c: CardRef) {
        add_to_bottom(g, Action::DiscardToHand(DiscardToHandAction::new(c)));
    }

    /// `upgrade()` (:43-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
