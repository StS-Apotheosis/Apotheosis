//! Java: com/megacrit/cardcrawl/cards/purple/Prostrate.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::mantra_power;

/// `Prostrate`.
pub struct Prostrate;

/// The generated id the class registers under (`CardId::Prostrate`).
pub const ID: CardId = CardId::Prostrate;

// `new Prostrate()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Prostrate {
    /// Everything it creates (ApplyPowerAction, MantraPower, GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39): the Mantra, then `new GainBlockAction(p, block)` (the two-argument form:
    /// no source).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (magic, block) = (g.cards[c].magic, g.cards[c].block);
        let power = mantra_power::new(g, Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        let a = GainBlockAction::with_target(Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   initializeDescription (:50-53): text
    //   makeCopy (:56-58): the constructor (`new`)
}
