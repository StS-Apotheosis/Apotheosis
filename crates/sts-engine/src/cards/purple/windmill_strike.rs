//! Java: com/megacrit/cardcrawl/cards/purple/WindmillStrike.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `WindmillStrike`.
pub struct WindmillStrike;

/// The generated id the class registers under (`CardId::WindmillStrike`).
pub const ID: CardId = CardId::WindmillStrike;

// `new WindmillStrike()` (:16-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WindmillStrike {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `onRetained()` (:36-38).
    fn on_retained(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        abstract_card::upgrade_damage(&mut g.cards[c], magic);
    }

    /// `use(p, m)` (:41-43).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:46-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
