//! Java: com/megacrit/cardcrawl/cards/red/SpotWeakness.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::spot_weakness_action::SpotWeaknessAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{PowerCtor, strength_power};

/// `SpotWeakness`.
pub struct SpotWeakness;

/// The generated id the class registers under (`CardId::SpotWeakness`).
pub const ID: CardId = CardId::SpotWeakness;

// `new SpotWeakness()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SpotWeakness {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33). The action gets StrengthPower's constructor (core code does not
    /// name a power class).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let a = SpotWeaknessAction::new(magic, m, PowerCtor(strength_power::new));
        add_to_bottom(g, Action::SpotWeakness(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
