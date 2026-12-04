//! Java: com/megacrit/cardcrawl/cards/red/Clash.java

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

/// `Clash`.
pub struct Clash;

/// The generated id the class registers under (`CardId::Clash`).
pub const ID: CardId = CardId::Clash;

// `new Clash()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Clash {
    /// Everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-40).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :36 VFXAction(ClashEffect, 0.1F): a queue slot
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

    /// `canUse(p, m)` (:43-57): the base checks, then no card in the hand may be a non-attack
    /// (Clash itself is one). `cantUseMessage` is display text.
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        let mut can_use = abstract_card::can_use_base(g, c, m);
        if !can_use {
            return false;
        }
        for &h in &g.player.hand {
            if g.cards[h].card_type() != CardType::Attack {
                can_use = false;
                // cantUseMessage: text
            }
        }
        can_use
    }

    /// `upgrade()` (:60-65).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:68-70): the constructor (`new`)
}
