//! Java: com/megacrit/cardcrawl/cards/blue/FTL.java

use crate::actions::Action;
use crate::actions::defect::ftl_action::FTLAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FTL`.
pub struct FTL;

/// The generated id the class registers under (`CardId::FTL`).
pub const ID: CardId = CardId::FTL;

// `new FTL()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FTL {
    /// Everything it creates (FTLAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        // :35
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = FTLAction::new(m.map(Creature::Monster), info, magic);
        add_to_bottom(g, Action::FTL(a));
        // rawDescription, initializeDescription: text
    }

    /// `applyPowers()` (:41-53).
    /// The base body; the rest writes the description (the count of cards played): text.
    fn apply_powers(g: &mut Game, c: CardRef) {
        abstract_card::apply_powers_base(g, c);
        // rawDescription, initializeDescription: text
    }

    /// `onMoveToDiscard()` (:56-59).
    /// Text only: no logic.
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {
        // rawDescription, initializeDescription: text
    }

    /// `upgrade()` (:69-75).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:62-66): card glow (rendering)
    //   makeCopy (:78-80): the constructor (`new`)
}
