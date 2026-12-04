//! Java: com/megacrit/cardcrawl/cards/blue/DoomAndGloom.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `DoomAndGloom`.
pub struct DoomAndGloom;

/// The generated id the class registers under (`CardId::DoomAndGloom`).
pub const ID: CardId = CardId::DoomAndGloom;

// `new DoomAndGloom()` (:20-38): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DoomAndGloom {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:41-46).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // SFXAction("ATTACK_HEAVY")
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // VFXAction(p, new CleaveEffect(), 0.1F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            card.damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
        let orb = orbs::new(g, OrbId::Dark);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
    }

    /// `upgrade()` (:49-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
