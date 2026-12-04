//! Java: com/megacrit/cardcrawl/cards/purple/JustLucky.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::scry_action::ScryAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `JustLucky`.
pub struct JustLucky;

/// The generated id the class registers under (`CardId::JustLucky`).
pub const ID: CardId = CardId::JustLucky;

// `new JustLucky()` (:20-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for JustLucky {
    /// Everything it creates (ScryAction, VFXAction, GainBlockAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-44).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (magic, block, damage, dt) = {
            let card = &g.cards[c];
            (
                card.magic,
                card.block,
                card.damage,
                card.damage_type_for_turn,
            )
        };
        let a = ScryAction::new(g, magic);
        add_to_bottom(g, Action::Scry(a));
        // :41 VFXAction(FlickCoinEffect, 0.3F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:47-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_block(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
