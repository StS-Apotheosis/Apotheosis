//! Java: com/megacrit/cardcrawl/cards/green/DaggerThrow.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DaggerThrow`.
pub struct DaggerThrow;

/// The generated id the class registers under (`CardId::DaggerThrow`).
pub const ID: CardId = CardId::DaggerThrow;

// `new DaggerThrow()` (:19-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DaggerThrow {
    /// Everything it creates (DamageAction, DrawCardAction, DiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-43).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let target = m.map(Creature::Monster);
        // :36-38 VFXAction(ThrowDaggerEffect): a queue slot, only when the target is not null
        if m.is_some() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :40
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :41
        let d = DrawCardAction::new(g, Some(Creature::Player), 1, false);
        add_to_bottom(g, Action::DrawCard(d));
        // :42, `new DiscardAction(p, p, 1, false)`: endTurn = false (:22-24)
        let a = DiscardAction::new(Creature::Player, Some(Creature::Player), 1, false, false);
        add_to_bottom(g, Action::Discard(a));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
