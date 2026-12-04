//! Java: com/megacrit/cardcrawl/cards/green/HeelHook.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::heel_hook_action::HeelHookAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `HeelHook`.
pub struct HeelHook;

/// The generated id the class registers under (`CardId::HeelHook`).
pub const ID: CardId = CardId::HeelHook;

// `new HeelHook()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for HeelHook {
    /// Everything it creates (HeelHookAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = HeelHookAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::HeelHook(a));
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
