//! Java: com/megacrit/cardcrawl/cards/green/MasterfulStab.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardColor, CardType};
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `MasterfulStab`.
pub struct MasterfulStab;

/// The generated id the class registers under (`CardId::MasterfulStab`).
pub const ID: CardId = CardId::MasterfulStab;

// `new MasterfulStab()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

/// `AbstractCard.updateCost(amt)` (J:cards/AbstractCard.java:2461-2482), the base method, ported
/// here as Blood for Blood ports it (`cards/red/blood_for_blood.rs`): the engine has no shared
/// copy. The else branch only logs.
fn update_cost(card: &mut Card, amt: i32) {
    let def = card.def();
    if (def.color != CardColor::Curse || card.id == CardId::Pride)
        && (def.card_type != CardType::Status || card.id == CardId::Slimed)
    {
        let mut tmp_cost = card.cost;
        let diff = card.cost - card.cost_for_turn;
        tmp_cost += amt;
        if tmp_cost < 0 {
            tmp_cost = 0;
        }
        if tmp_cost != card.cost {
            card.is_cost_modified = true;
            card.cost = tmp_cost;
            card.cost_for_turn = card.cost - diff;
            if card.cost_for_turn < 0 {
                card.cost_for_turn = 0;
            }
        }
    }
    // else: "Curses/Statuses cannot have their costs modified" (logged)
}

impl CardClass for MasterfulStab {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `tookDamage()` (:32-34).
    fn took_damage(g: &mut Game, c: CardRef) {
        update_cost(&mut g.cards[c], 1);
    }

    /// `use(p, m)` (:37-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a)); // :38
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
