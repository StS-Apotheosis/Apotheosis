//! Java: com/megacrit/cardcrawl/cards/blue/MeteorStrike.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `MeteorStrike`.
pub struct MeteorStrike;

/// The generated id the class registers under (`CardId::MeteorStrike`).
pub const ID: CardId = CardId::MeteorStrike;

// `new MeteorStrike()` (:21-37): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MeteorStrike {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:40-51).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :42 VFXAction(WeightyImpactEffect): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :45 WaitAction(0.8F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        for _ in 0..g.cards[c].magic {
            let orb = orbs::new(g, OrbId::Plasma);
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
    }

    /// `upgrade()` (:54-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 6);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}
