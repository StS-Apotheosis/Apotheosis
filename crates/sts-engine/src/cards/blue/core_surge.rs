//! Java: com/megacrit/cardcrawl/cards/blue/CoreSurge.java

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
use crate::powers::artifact_power;

/// `CoreSurge`.
pub struct CoreSurge;

/// The generated id the class registers under (`CardId::CoreSurge`).
pub const ID: CardId = CardId::CoreSurge;

// `new CoreSurge()` (:18-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CoreSurge {
    /// Everything it creates (DamageAction, ApplyPowerAction, ArtifactPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-40).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        // :38
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :39, `new ArtifactPower(p, this.magicNumber)`
        let w = artifact_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), w, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:43-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
