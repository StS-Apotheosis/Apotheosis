//! Java: com/megacrit/cardcrawl/cards/purple/TalkToTheHand.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::block_return_power;

/// `TalkToTheHand`.
pub struct TalkToTheHand;

/// The generated id the class registers under (`CardId::TalkToTheHand`).
pub const ID: CardId = CardId::TalkToTheHand;

// `new TalkToTheHand()` (:18-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for TalkToTheHand {
    /// Everything it creates (DamageAction, ApplyPowerAction, BlockReturnPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-40).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :39 the power goes on the monster, sourced by the player.
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        let power = block_return_power::new(target.expect("TalkToTheHand targets an enemy"), magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), power, magic);
        add_to_bottom(g, Action::ApplyPower(a));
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
