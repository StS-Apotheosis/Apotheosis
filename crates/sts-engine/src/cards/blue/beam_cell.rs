//! Java: com/megacrit/cardcrawl/cards/blue/BeamCell.java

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
use crate::powers::vulnerable_power;

/// `BeamCell`.
pub struct BeamCell;

/// The generated id the class registers under (`CardId::BeamCell`).
pub const ID: CardId = CardId::BeamCell;

// `new BeamCell()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BeamCell {
    /// Everything it creates (DamageAction, ApplyPowerAction, VulnerablePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        // :37
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38, `new ApplyPowerAction(m, p, new VulnerablePower(m, magicNumber, false), magicNumber,
        // true, NONE)`: `isFast = true` only picks the duration, 0.1 as under FAST_MODE.
        let owner = target.expect("Beam Cell targets an enemy");
        let v = vulnerable_power::new(g, owner, magic, false);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), v, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:47-53).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:42-44): the constructor (`new`)
}
