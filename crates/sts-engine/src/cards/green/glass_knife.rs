//! Java: com/megacrit/cardcrawl/cards/green/GlassKnife.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::modify_damage_action::ModifyDamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `GlassKnife`.
pub struct GlassKnife;

/// The generated id the class registers under (`CardId::GlassKnife`).
pub const ID: CardId = CardId::GlassKnife;

// `new GlassKnife()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for GlassKnife {
    /// Everything it creates (DamageAction, ModifyDamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, uuid) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.uuid)
        };
        let target = m.map(Creature::Monster);
        // :34 and :35: two hits (the attack effects are cosmetic)
        for _ in 0..2 {
            let info = DamageInfo::new(Some(Creature::Player), damage, dt);
            let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
        // :36
        add_to_bottom(g, Action::ModifyDamage(ModifyDamageAction::new(uuid, -2)));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
