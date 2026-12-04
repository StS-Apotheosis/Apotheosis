//! Java: com/megacrit/cardcrawl/cards/curses/Pain.java — unplayable (cost -2); while it is in the
//! hand, every other card played costs the player 1 HP.

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Pain`.
pub struct Pain;

/// The generated id the class registers under (`CardId::Pain`).
pub const ID: CardId = CardId::Pain;

// `new Pain()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Pain {
    /// Everything it creates (LoseHPAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-31): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `triggerOnOtherCardPlayed(c)` (:34-36): `LoseHPAction(player, player, 1)` on top of the
    /// queue (called for each hand card but the played one, `CardGroup.triggerOnOtherCardPlayed`).
    fn trigger_on_other_card_played(g: &mut Game, _this: CardRef, _c: CardRef) {
        let p = Some(Creature::Player);
        add_to_top(g, Action::LoseHP(LoseHPAction::new(p, p, 1)));
    }

    /// `upgrade()` (:39-40): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
