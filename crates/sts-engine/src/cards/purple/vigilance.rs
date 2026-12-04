//! Java: com/megacrit/cardcrawl/cards/purple/Vigilance.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `Vigilance`.
pub struct Vigilance;

/// The generated id the class registers under (`CardId::Vigilance`).
pub const ID: CardId = CardId::Vigilance;

// `new Vigilance()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Vigilance {
    /// Everything it creates (GainBlockAction, ChangeStanceAction, CalmStance) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35): `new GainBlockAction(p, block)` (the two-argument form: no source), then
    /// Calm, both at the bottom.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::with_target(Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let a = ChangeStanceAction::new(StanceId::Calm);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
