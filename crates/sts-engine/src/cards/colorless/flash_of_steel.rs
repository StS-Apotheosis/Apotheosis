//! Java: com/megacrit/cardcrawl/cards/colorless/FlashOfSteel.java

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

/// `FlashOfSteel`.
pub struct FlashOfSteel;

/// The generated id the class registers under (`CardId::FlashOfSteel`).
pub const ID: CardId = CardId::FlashOfSteel;

// `new FlashOfSteel()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FlashOfSteel {
    /// Ported in full (M3 track X): everything it creates (DamageAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36): the hit (the attack effect is cosmetic), then a draw.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let p = Some(Creature::Player);
        let info = DamageInfo::new(p, damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let d = DrawCardAction::new(g, p, 1, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
