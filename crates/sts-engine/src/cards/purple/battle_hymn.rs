//! Java: com/megacrit/cardcrawl/cards/purple/BattleHymn.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::battle_hymn_power;

/// `BattleHymn`.
pub struct BattleHymn;

/// The generated id the class registers under (`CardId::BattleHymn`).
pub const ID: CardId = CardId::BattleHymn;

// `new BattleHymn()` (:16-31): the constructor's values come from the jar dump (`CardDef`).
// `cardsToPreview = new Smite()` (:30) is display.

impl CardClass for BattleHymn {
    /// Everything it creates (ApplyPowerAction, BattleHymnPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = battle_hymn_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // :43-44 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
