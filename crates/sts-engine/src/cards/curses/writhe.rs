//! Java: com/megacrit/cardcrawl/cards/curses/Writhe.java — `use` and `upgrade` are empty
//! (:28-34); the constructor's values (cost -2, CURSE, NONE, `isInnate`, which
//! `CardGroup.initializeDeck` reads) come from the jar dump (`CardDef`). It is unplayable
//! (`AbstractCard.canUse`: a curse below cost -1 without Blue Candle).

use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Writhe`.
pub struct Writhe;

/// The generated id the class registers under (`CardId::Writhe`).
pub const ID: CardId = CardId::Writhe;

// `new Writhe()` (:13-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Writhe {
    /// Nothing to create.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-30): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:33-34): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
