//! Java: com/megacrit/cardcrawl/cards/red/Carnage.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Carnage`.
pub struct Carnage;

/// The generated id the class registers under (`CardId::Carnage`).
pub const ID: CardId = CardId::Carnage;

// `new Carnage()` (:21-35): the constructor's values (ethereal) come from the jar dump
// (`CardDef`). Its ethereal exhaust is the base `triggerOnEndOfPlayerTurn`.

impl CardClass for Carnage {
    /// Ported in full (M2 T1b): the ethereal path (ExhaustSpecificCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-54), the FAST_MODE branch: six `VFXAction`s, then the hit.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // `m.hb.cX` dereferences the target: an enemy-target card is never used without one.
        let m = m.expect("Carnage.use dereferences its target");
        // VFXAction(ViolentAttackEffect)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        for _ in 0..5 {
            // VFXAction(StarBounceEffect)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, Some(Creature::Monster(m)), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:57-62).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 8);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:65-67): the constructor (`new`)
}
