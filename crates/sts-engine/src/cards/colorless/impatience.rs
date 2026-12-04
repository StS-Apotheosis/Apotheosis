//! Java: com/megacrit/cardcrawl/cards/colorless/Impatience.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::conditional_draw_action::ConditionalDrawAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Impatience`.
pub struct Impatience;

/// The generated id the class registers under (`CardId::Impatience`).
pub const ID: CardId = CardId::Impatience;

// `new Impatience()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

// Private helpers with no logic to port:
//   shouldGlow() (:41-49): only `triggerOnGlowCheck`'s (card glow: rendering)

impl CardClass for Impatience {
    /// Ported in full (M3 track X): everything it creates (ConditionalDrawAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ConditionalDrawAction(magicNumber, ATTACK)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let a = ConditionalDrawAction::new(magic, CardType::Attack);
        add_to_bottom(g, Action::ConditionalDraw(a));
    }

    /// `upgrade()` (:52-57).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:37-39): card glow (rendering)
    //   makeCopy (:60-62): the constructor (`new`)
}
