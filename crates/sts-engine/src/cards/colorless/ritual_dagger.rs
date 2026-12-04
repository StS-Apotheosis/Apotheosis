//! Java: com/megacrit/cardcrawl/cards/colorless/RitualDagger.java
//!
//! `misc` is the dagger's grown damage (15 at first): `CardLibrary.getCopy(key, upgrades, misc)`
//! makes `baseDamage` and `damage` `misc` (J:helpers/CardLibrary.java:955-984), and a kill grows it
//! on every instance with the card's uuid (RitualDaggerAction). Its `applyPowers` writes
//! `baseBlock` (not `baseDamage`) from `misc`, as the jar does.

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::ritual_dagger_action::RitualDaggerAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `RitualDagger`.
pub struct RitualDagger;

/// The generated id the class registers under (`CardId::RitualDagger`).
pub const ID: CardId = CardId::RitualDagger;

// `new RitualDagger()` (:15-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for RitualDagger {
    /// Ported in full (M3 track X): everything it creates (RitualDaggerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-37): `RitualDaggerAction(m, DamageInfo(p, damage, damageTypeForTurn),
    /// magicNumber, uuid)`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = RitualDaggerAction::new(m.map(Creature::Monster), info, card.magic, card.uuid);
        add_to_bottom(g, Action::RitualDagger(a));
    }

    /// `applyPowers()` (:40-44): `baseBlock = misc`, then the base body.
    fn apply_powers(g: &mut Game, c: CardRef) {
        g.cards[c].base_block = g.cards[c].misc;
        abstract_card::apply_powers_base(g, c);
        // initializeDescription: text
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_magic_number(card, 2);
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
