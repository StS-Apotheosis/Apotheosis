//! Java: com/megacrit/cardcrawl/cards/red/IronWave.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `IronWave`.
pub struct IronWave;

/// The generated id the class registers under (`CardId::IronWave`).
pub const ID: CardId = CardId::IronWave;

// `new IronWave()` (:20-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for IronWave {
    /// Everything it creates (GainBlockAction, WaitAction, VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-45). `p` is never null here.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let block = g.cards[c].block;
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
        // :39 WaitAction(0.1F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        if m.is_some() {
            // :41 VFXAction(IronWaveEffect, 0.5F): a queue slot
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

    /// `upgrade()` (:48-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
