//! Java: com/megacrit/cardcrawl/cards/curses/CurseOfTheBell.java — `use` and `upgrade` are
//! empty (:27-33); the constructor's values (cost -2, CURSE, SPECIAL rarity, NONE) come from the
//! jar dump (`CardDef`). It is unplayable (`AbstractCard.canUse`: a curse below cost -1 without
//! Blue Candle). Calling Bell adds it (M3).

use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CurseOfTheBell`.
pub struct CurseOfTheBell;

/// The generated id the class registers under (`CardId::CurseOfTheBell`).
pub const ID: CardId = CardId::CurseOfTheBell;

// `new CurseOfTheBell()` (:13-25): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CurseOfTheBell {
    /// Nothing to create.
    const PORTED: bool = true;

    /// `use(p, m)` (:28-29): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:32-33): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:36-38): the constructor (`new`)
}
