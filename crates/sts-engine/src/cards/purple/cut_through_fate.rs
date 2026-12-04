//! Java: com/megacrit/cardcrawl/cards/purple/CutThroughFate.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::scry_action::ScryAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CutThroughFate`.
pub struct CutThroughFate;

/// The generated id the class registers under (`CardId::CutThroughFate`).
pub const ID: CardId = CardId::CutThroughFate;

// `new CutThroughFate()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CutThroughFate {
    /// Everything it creates (DamageAction, ScryAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-40): the hit, the scry (its constructor reads Golden Eye now), one card;
    /// `new DrawCardAction(p, 1)` is `this(p, 1, false)`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let a = ScryAction::new(g, magic);
        add_to_bottom(g, Action::Scry(a));
        let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:43-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
