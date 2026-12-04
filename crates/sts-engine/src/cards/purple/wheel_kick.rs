//! Java: com/megacrit/cardcrawl/cards/purple/WheelKick.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `WheelKick`.
pub struct WheelKick;

/// The generated id the class registers under (`CardId::WheelKick`).
pub const ID: CardId = CardId::WheelKick;

// `new WheelKick()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WheelKick {
    /// Everything it creates (DamageAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
