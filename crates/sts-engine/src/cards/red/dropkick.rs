//! Java: com/megacrit/cardcrawl/cards/red/Dropkick.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::dropkick_action::DropkickAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Dropkick`.
pub struct Dropkick;

/// The generated id the class registers under (`CardId::Dropkick`).
pub const ID: CardId = CardId::Dropkick;

// `new Dropkick()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Dropkick {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DropkickAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::Dropkick(a));
    }

    /// `upgrade()` (:49-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:37-46): card glow (rendering)
    //   makeCopy (:57-59): the constructor (`new`)
}
