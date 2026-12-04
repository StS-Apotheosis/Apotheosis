//! Java: com/megacrit/cardcrawl/cards/blue/BiasedCognition.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{bias_power, focus_power};

/// `BiasedCognition`.
pub struct BiasedCognition;

/// The generated id the class registers under (`CardId::BiasedCognition`).
pub const ID: CardId = CardId::BiasedCognition;

// `new BiasedCognition()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BiasedCognition {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let focus = focus_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, focus, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        let bias = bias_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, p, p, bias, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
