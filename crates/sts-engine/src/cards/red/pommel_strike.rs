//! Java: com/megacrit/cardcrawl/cards/red/PommelStrike.java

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

/// `PommelStrike`.
pub struct PommelStrike;

/// The generated id the class registers under (`CardId::PommelStrike`).
pub const ID: CardId = CardId::PommelStrike;

// `new PommelStrike()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PommelStrike {
    /// Everything it creates (DamageAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39). `new DrawCardAction(p, n)` is `this(p, n, false)`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:42-50). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}
