//! Java: com/megacrit/cardcrawl/cards/purple/SignatureMove.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SignatureMove`.
pub struct SignatureMove;

/// The generated id the class registers under (`CardId::SignatureMove`).
pub const ID: CardId = CardId::SignatureMove;

// `new SignatureMove()` (:19-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SignatureMove {
    /// Everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-41).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :37 VFXAction(ClashEffect, 0.1F): a queue slot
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

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 10);
        }
    }

    /// `canUse(p, m)` (:52-66).
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        let mut can_use = abstract_card::can_use_base(g, c, m);
        if !can_use {
            return false;
        }
        for &h in &g.player.hand {
            if g.cards[h].card_type() == CardType::Attack && h != c {
                can_use = false;
                // cantUseMessage: text
            }
        }
        can_use
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:69-84): card glow (rendering)
    //   makeCopy (:87-89): the constructor (`new`)
}
