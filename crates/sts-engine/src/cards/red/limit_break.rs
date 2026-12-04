//! Java: com/megacrit/cardcrawl/cards/red/LimitBreak.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::limit_break_action::LimitBreakAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{PowerCtor, strength_power};

/// `LimitBreak`.
pub struct LimitBreak;

/// The generated id the class registers under (`CardId::LimitBreak`).
pub const ID: CardId = CardId::LimitBreak;

// `new LimitBreak()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for LimitBreak {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32). The action gets StrengthPower's constructor (core code does not
    /// name a power class).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let a = LimitBreakAction::new(PowerCtor(strength_power::new));
        add_to_bottom(g, Action::LimitBreak(a));
    }

    /// `upgrade()` (:40-47): the upgrade stops exhausting. The description change is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.exhaust = false;
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:35-37): the constructor (`new`)
}
