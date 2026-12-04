//! Java: com/megacrit/cardcrawl/cards/green/Reflex.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Reflex`.
pub struct Reflex;

/// The generated id the class registers under (`CardId::Reflex`).
pub const ID: CardId = CardId::Reflex;

// `new Reflex()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Reflex {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `canUse(p, m)` (:37-40): never playable. `cantUseMessage` is display text.
    fn can_use(_g: &Game, _c: CardRef, _m: Option<MonRef>) -> bool {
        false
    }

    /// `triggerOnManualDiscard()` (:43-45): `addToBot(new DrawCardAction(player, magicNumber))`.
    fn trigger_on_manual_discard(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:48-55). The description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:58-60): the constructor (`new`)
}
