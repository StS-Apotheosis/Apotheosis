//! Java: com/megacrit/cardcrawl/cards/curses/Normality.java — unplayable (cost -2); while in
//! the hand, no card can be played once three have been played this turn (`canPlay`, which
//! `AbstractCard.hasEnoughEnergy` asks of every hand card).

use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Normality`.
pub struct Normality;

/// The generated id the class registers under (`CardId::Normality`).
pub const ID: CardId = CardId::Normality;

/// `PLAY_LIMIT` (:13), a static constant; `canPlay` writes the literal 3.
const PLAY_LIMIT: usize = 3;

// `new Normality()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Normality {
    /// Nothing to create.
    const PORTED: bool = true;

    /// `canPlay(card)` (:30-37): false for any card once `cardsPlayedThisTurn` holds three.
    /// `cantUseMessage` is display text.
    fn can_play(g: &Game, _this: CardRef, _card: CardRef) -> bool {
        g.am.cards_played_this_turn.len() < PLAY_LIMIT
    }

    /// `use(p, m)` (:40-41): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `applyPowers()` (:44-63): the base body; the rest writes `rawDescription` (text).
    fn apply_powers(g: &mut Game, c: CardRef) {
        abstract_card::apply_powers_base(g, c);
        // rawDescription by cardsPlayedThisTurn.size(), initializeDescription: text
    }

    /// `upgrade()` (:66-67): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:70-72): the constructor (`new`)
}
