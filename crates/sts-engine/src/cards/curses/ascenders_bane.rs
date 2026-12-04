//! Java: com/megacrit/cardcrawl/cards/curses/AscendersBane.java — `use` and `upgrade` are empty
//! (:29-34); the constructor's values (cost -2, CURSE, NONE, ethereal) come from the jar dump
//! (`CardDef`). It exhausts at the end of the turn through the base `triggerOnEndOfPlayerTurn`.

use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `AscendersBane`.
pub struct AscendersBane;

/// The generated id the class registers under (`CardId::AscendersBane`).
pub const ID: CardId = CardId::AscendersBane;

impl CardClass for AscendersBane {
    /// Ported in full (M2 T1b): the ethereal path (ExhaustSpecificCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-30): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:33-34): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
