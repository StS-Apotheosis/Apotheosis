//! Java: com/megacrit/cardcrawl/cards/purple/Study.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::study_power;

/// `Study`.
pub struct Study;

/// The generated id the class registers under (`CardId::Study`).
pub const ID: CardId = CardId::Study;

// `new Study()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Study {
    /// Everything it creates (ApplyPowerAction, StudyPower, Insight) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = study_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:39-41): the constructor (`new`)
}
