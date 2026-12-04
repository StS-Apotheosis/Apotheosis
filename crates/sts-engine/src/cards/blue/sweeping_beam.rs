//! Java: com/megacrit/cardcrawl/cards/blue/SweepingBeam.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SweepingBeam`.
pub struct SweepingBeam;

/// The generated id the class registers under (`CardId::SweepingBeam`).
pub const ID: CardId = CardId::SweepingBeam;

// `new SweepingBeam()` (:20-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SweepingBeam {
    /// Everything it creates (SFXAction, VFXAction, DamageAllEnemiesAction, DrawCardAction) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-46).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :42 VFXAction(p, SweepingBeamEffect, 0.4F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        let magic = card.magic;
        // AttackEffect.FIRE: cosmetic
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            card.damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:49-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
