//! Java: com/megacrit/cardcrawl/cards/purple/Pray.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::mantra_power;

/// `Pray`.
pub struct Pray;

/// The generated id the class registers under (`CardId::Pray`).
pub const ID: CardId = CardId::Pray;

// `new Pray()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Pray {
    /// Everything it creates (ApplyPowerAction, MantraPower, MakeTempCardInDrawPileAction, Insight) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = mantra_power::new(g, Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        // :38 `cardsToPreview.makeStatEquivalentCopy()` (the preview is a fresh `new Insight()`)
        let mut preview = abstract_card::make_copy(CardId::Insight, &mut g.ids);
        let copy = abstract_card::make_stat_equivalent_copy_in(
            g,
            abstract_card::CardAt::Value(&mut preview),
        );
        let card = g.cards.push(copy);
        let a = MakeTempCardInDrawPileAction::new4(card, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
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
