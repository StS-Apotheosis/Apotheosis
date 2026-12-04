//! Java: com/megacrit/cardcrawl/cards/purple/Wallop.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::wallop_action::WallopAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Wallop`.
pub struct Wallop;

/// The generated id the class registers under (`CardId::Wallop`).
pub const ID: CardId = CardId::Wallop;

// `new Wallop()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Wallop {
    /// Everything it creates (WallopAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = WallopAction::new(m.map(Creature::Monster), info);
        add_to_bottom(g, Action::Wallop(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
