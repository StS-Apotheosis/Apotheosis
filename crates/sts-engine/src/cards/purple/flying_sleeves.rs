//! Java: com/megacrit/cardcrawl/cards/purple/FlyingSleeves.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `FlyingSleeves`.
pub struct FlyingSleeves;

/// The generated id the class registers under (`CardId::FlyingSleeves`).
pub const ID: CardId = CardId::FlyingSleeves;

// `new FlyingSleeves()` (:21-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FlyingSleeves {
    /// Everything it creates (DamageAction, SFXAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-57).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        for _ in 0..2 {
            if m.is_some() {
                // SFXAction x2, VFXAction(AnimatedSlashEffect) (:40-44, :49-53)
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            }
            let card = &g.cards[c];
            let info = DamageInfo::new(
                Some(Creature::Player),
                card.damage,
                card.damage_type_for_turn,
            );
            let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    /// `upgrade()` (:65-70).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:60-62): the constructor (`new`)
}
