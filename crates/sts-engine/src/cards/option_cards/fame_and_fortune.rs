//! Java: com/megacrit/cardcrawl/cards/optionCards/FameAndFortune.java

use crate::actions::Action;
use crate::actions::common::gain_gold_action::GainGoldAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FameAndFortune`.
pub struct FameAndFortune;

/// The generated id the class registers under (`CardId::FameAndFortune`).
pub const ID: CardId = CardId::FameAndFortune;

// `new FameAndFortune()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FameAndFortune {
    /// Everything it creates (GainGoldAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // this.onChoseThisOption()
        Self::on_chose_this_option(g, c);
    }

    /// `onChoseThisOption()` (:39-43).
    fn on_chose_this_option(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        // RainingGoldEffect (effectList), SpotlightPlayerEffect (effectsQueue): cosmetic
        add_to_bottom(g, Action::GainGold(GainGoldAction::new(magic)));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
