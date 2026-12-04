//! Java: com/megacrit/cardcrawl/cards/green/Accuracy.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::accuracy_power;

/// `Accuracy`.
pub struct Accuracy;

/// The generated id the class registers under (`CardId::Accuracy`).
pub const ID: CardId = CardId::Accuracy;

// `new Accuracy()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Accuracy {
    /// Everything it creates (ApplyPowerAction, AccuracyPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let pw = accuracy_power::new(g, Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
