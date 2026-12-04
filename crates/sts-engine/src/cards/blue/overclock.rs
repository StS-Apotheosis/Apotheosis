//! Java: com/megacrit/cardcrawl/cards/blue/Overclock.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Overclock`.
pub struct Overclock;

/// The generated id the class registers under (`CardId::SteamPower`).
pub const ID: CardId = CardId::SteamPower;

// `new Overclock()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Overclock {
    /// Everything it creates (DrawCardAction, MakeTempCardInDiscardAction, Burn) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // :35, `new DrawCardAction(p, magicNumber, false)`
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
        // :36, `new MakeTempCardInDiscardAction(new Burn(), 1)`
        let tmpl = abstract_card::make_copy(CardId::Burn, &mut g.ids);
        let tmpl = g.cards.push(tmpl);
        let a = MakeTempCardInDiscardAction::new(tmpl, 1);
        add_to_bottom(g, Action::MakeTempCardInDiscard(a));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
