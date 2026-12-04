//! Java: com/megacrit/cardcrawl/cards/red/Bash.java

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

/// `Bash`.
pub struct Bash;

/// The generated id the class registers under (`CardId::Bash`).
pub const ID: CardId = CardId::Bash;

impl CardClass for Bash {
    /// Ported in full (M0).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-48), the non-debug branch.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let owner = target.expect("Bash targets an enemy");
        let v = vulnerable_power::new(g, owner, magic, false);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), v, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:50-57).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }
}
