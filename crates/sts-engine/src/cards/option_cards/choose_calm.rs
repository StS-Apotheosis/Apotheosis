//! Java: com/megacrit/cardcrawl/cards/optionCards/ChooseCalm.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `ChooseCalm`.
pub struct ChooseCalm;

/// The generated id the class registers under (`CardId::Calm`).
pub const ID: CardId = CardId::Calm;

// `new ChooseCalm()` (:14-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ChooseCalm {
    /// Everything it creates (ChangeStanceAction, CalmStance) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-30).
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // An empty override: the option is never played.
    }

    /// `onChoseThisOption()` (:33-35).
    fn on_chose_this_option(g: &mut Game, _c: CardRef) {
        let a = ChangeStanceAction::new(StanceId::Calm);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:38-39).
    fn upgrade(_card: &mut Card) {
        // An empty override.
    }

    // Overrides with no logic to port:
    //   makeCopy (:42-44): the constructor (`new`)
}
