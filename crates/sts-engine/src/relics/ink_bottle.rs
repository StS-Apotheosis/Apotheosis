//! Java: com/megacrit/cardcrawl/relics/InkBottle.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `InkBottle`.
pub struct InkBottle;

/// The generated id the class registers under (`RelicId::InkBottle`).
pub const ID: RelicId = RelicId::InkBottle;

// `new InkBottle()` (:13-16): `Relic::make_copy` builds the object from the jar dump, whose
// `counter` is the constructor's 0; there are no other field initialisers.

impl RelicClass for InkBottle {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:24-36): every card used counts (the counter is never reset
    /// at battle start, so it carries a spec's value into the combat; `counter++` is Java int
    /// arithmetic); the tenth resets it and queues a RelicAbove placeholder, then
    /// `DrawCardAction(1)` (`this(null, 1, false)`), at the bottom. The ninth only pulses.
    fn on_use_card(g: &mut Game, i: usize, _card: CardRef, _action: &mut UseCardAction) {
        let r = &mut g.player.relics[i];
        r.counter = r.counter.wrapping_add(1);
        if r.counter == 10 {
            r.counter = 0;
            // flash, pulse = false: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let a = DrawCardAction::new(g, None, 1, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
        // counter == 9: beginPulse, pulse = true: render state
    }

    /// `atBattleStart()` (:39-44): `counter == 9` only starts the pulse (render state).
    fn at_battle_start(_g: &mut Game, _i: usize) {}

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   makeCopy (:47-49): the constructor (`new`)
}
