//! Java: com/megacrit/cardcrawl/cards/green/EndlessAgony.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::cards::abstract_card::{self, CardAt, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `EndlessAgony`.
pub struct EndlessAgony;

/// The generated id the class registers under (`CardId::EndlessAgony`).
pub const ID: CardId = CardId::EndlessAgony;

// `new EndlessAgony()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EndlessAgony {
    /// Everything it creates (MakeTempCardInHandAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `triggerWhenDrawn()` (:34-36).
    fn trigger_when_drawn(g: &mut Game, c: CardRef) {
        // :35: `makeStatEquivalentCopy()` is evaluated before the action is queued.
        let copy = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(c));
        let copy = g.cards.push(copy);
        let a = MakeTempCardInHandAction::new(g, copy, 1);
        add_to_top(g, Action::MakeTempCardInHand(a));
    }

    /// `use(p, m)` (:39-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
