//! Java: com/megacrit/cardcrawl/cards/green/Eviscerate.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Eviscerate`.
pub struct Eviscerate;

/// The generated id the class registers under (`CardId::Eviscerate`).
pub const ID: CardId = CardId::Eviscerate;

// `new Eviscerate()` (:19-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Eviscerate {
    /// Everything it creates (DamageAction) is ported; its `makeCopy()` writes its receiver (`on_make_copy`).
    const PORTED: bool = true;

    /// `didDiscard()` (:35-37).
    fn did_discard(g: &mut Game, c: CardRef) {
        let cft = g.cards[c].cost_for_turn;
        abstract_card::set_cost_for_turn(&mut g.cards[c], cft - 1);
    }

    /// `triggerWhenDrawn()` (:40-43).
    fn trigger_when_drawn(g: &mut Game, c: CardRef) {
        // super.triggerWhenDrawn(): the base body is empty.
        let v = g.cards[c].cost - g.am.total_discarded_this_turn;
        abstract_card::set_cost_for_turn(&mut g.cards[c], v);
    }

    /// `atTurnStart()` (:46-49).
    fn at_turn_start(g: &mut Game, c: CardRef) {
        abstract_card::reset_attributes(&mut g.cards[c]);
        abstract_card::apply_powers(g, c);
    }

    /// `use(p, m)` (:52-56).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = (g.cards[c].damage, g.cards[c].damage_type_for_turn);
        let target = m.map(Creature::Monster);
        for _ in 0..3 {
            // :53-55, three DamageActions (SLASH_HEAVY: cosmetic)
            let info = DamageInfo::new(Some(Creature::Player), damage, dt);
            let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    /// `upgrade()` (:59-64).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    /// `makeCopy()` (:67-74).
    fn on_make_copy(g: &Game, src: &mut Card) {
        // `new Eviscerate()` is the copy; then, `CardCrawlGame.dungeon != null && currMapNode !=
        // null && phase == COMBAT`: the receiver's cost for the turn.
        if g.room.phase == RoomPhase::Combat {
            let v = src.cost - g.am.total_discarded_this_turn;
            abstract_card::set_cost_for_turn(src, v);
        }
    }
}
