//! Java: com/megacrit/cardcrawl/cards/purple/ReachHeaven.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ReachHeaven`.
pub struct ReachHeaven;

/// The generated id the class registers under (`CardId::ReachHeaven`).
pub const ID: CardId = CardId::ReachHeaven;

// `new ReachHeaven()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ReachHeaven {
    /// Everything it creates (DamageAction, MakeTempCardInDrawPileAction, ThroughViolence) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // AttackEffect.SLASH_HEAVY: cosmetic
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :37 `this.cardsToPreview` (a `new ThroughViolence()` of the constructor, :30) is the
        // action's template; the action copies it. The preview is not engine state, so a fresh
        // one stands in (as Alpha's does). A hidden insert at a random spot: the make-temp
        // action carries its `know` rule.
        let preview = abstract_card::new_card(g, CardId::ThroughViolence);
        let template = g.cards.push(preview);
        let a = MakeTempCardInDrawPileAction::new(template, 1, true, true, false);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:41-43): the constructor (`new`)
}
