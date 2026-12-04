//! Java: com/megacrit/cardcrawl/cards/green/Flechettes.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::flechette_action::FlechetteAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Flechettes`.
pub struct Flechettes;

/// The generated id the class registers under (`CardId::Flechettes`).
pub const ID: CardId = CardId::Flechettes;

// `new Flechettes()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Flechettes {
    /// Everything it creates (FlechetteAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let info = DamageInfo::new(
            Some(Creature::Player),
            g.cards[c].damage,
            g.cards[c].damage_type_for_turn,
        );
        let a = FlechetteAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::Flechette(a));
        // rawDescription, initializeDescription: text
    }

    /// `applyPowers()` (:39-58).
    /// `super.applyPowers()`, then the count of the skills in the hand, which goes only into the
    /// description (text).
    fn apply_powers(g: &mut Game, c: CardRef) {
        abstract_card::apply_powers_base(g, c);
        // count, rawDescription, initializeDescription: text
    }

    /// `onMoveToDiscard()` (:61-64).
    /// Text only (`rawDescription`, `initializeDescription`).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {}

    /// `upgrade()` (:67-72).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:75-77): the constructor (`new`)
}
