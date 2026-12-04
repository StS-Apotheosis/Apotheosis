//! Java: com/megacrit/cardcrawl/cards/green/SneakyStrike.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::gain_energy_if_discard_action::GainEnergyIfDiscardAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SneakyStrike`.
pub struct SneakyStrike;

/// The generated id the class registers under (`CardId::UnderhandedStrike`).
pub const ID: CardId = CardId::UnderhandedStrike;

// `new SneakyStrike()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SneakyStrike {
    /// Everything it creates (DamageAction, GainEnergyIfDiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        // :36, attackEffect SLASH_DIAGONAL: cosmetic.
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :37
        let a = GainEnergyIfDiscardAction::new(2);
        add_to_bottom(g, Action::GainEnergyIfDiscard(a));
    }

    /// `upgrade()` (:49-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:41-46): card glow (rendering)
    //   makeCopy (:57-59): the constructor (`new`)
}
