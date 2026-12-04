//! Java: com/megacrit/cardcrawl/cards/red/Havoc.java

use crate::actions::Action;
use crate::actions::common::play_top_card_action::PlayTopCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::{MonRef, monster_group};

/// `Havoc`.
pub struct Havoc;

/// The generated id the class registers under (`CardId::Havoc`).
pub const ID: CardId = CardId::Havoc;

// `new Havoc()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Havoc {
    /// Ported in full (M2 T1b): PlayTopCardAction and UnlimboAction are ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32): the target is drawn on `cardRandomRng` when Havoc is used, before
    /// its action is queued.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let target = monster_group::get_random_monster_card_random(g, None, true);
        let a = PlayTopCardAction::new(target.map(Creature::Monster), true);
        add_to_bottom(g, Action::PlayTopCard(a));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
