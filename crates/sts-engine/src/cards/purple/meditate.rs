//! Java: com/megacrit/cardcrawl/cards/purple/Meditate.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::watcher::meditate_action::MeditateAction;
use crate::actions::watcher::press_end_turn_button_action::PressEndTurnButtonAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `Meditate`.
pub struct Meditate;

/// The generated id the class registers under (`CardId::Meditate`).
pub const ID: CardId = CardId::Meditate;

// `new Meditate()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Meditate {
    /// Everything it creates (MeditateAction, ChangeStanceAction, CalmStance,
    /// PressEndTurnButtonAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::Meditate(MeditateAction::new(magic)));
        add_to_bottom(
            g,
            Action::ChangeStance(ChangeStanceAction::new(StanceId::Calm)),
        );
        add_to_bottom(
            g,
            Action::PressEndTurnButton(PressEndTurnButtonAction::new()),
        );
    }

    /// `upgrade()` (:40-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
