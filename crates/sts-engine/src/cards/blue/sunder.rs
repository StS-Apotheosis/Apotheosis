//! Java: com/megacrit/cardcrawl/cards/blue/Sunder.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::sunder_action::SunderAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Sunder`.
pub struct Sunder;

/// The generated id the class registers under (`CardId::Sunder`).
pub const ID: CardId = CardId::Sunder;

// `new Sunder()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Sunder {
    /// Everything it creates (VFXAction, WaitAction, SunderAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :36 VFXAction(WeightyImpactEffect): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            // :37 WaitAction(0.8F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        }
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = SunderAction::new(m.map(Creature::Monster), info, 3);
        add_to_bottom(g, Action::Sunder(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 8);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
