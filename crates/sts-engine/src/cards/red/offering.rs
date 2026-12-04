//! Java: com/megacrit/cardcrawl/cards/red/Offering.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Offering`.
pub struct Offering;

/// The generated id the class registers under (`CardId::Offering`).
pub const ID: CardId = CardId::Offering;

// `new Offering()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Offering {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:37-47): lose 6 HP, gain 2 energy (literals), draw `magicNumber`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // FAST_MODE: VFXAction(OfferingEffect, 0.1F); either branch queues one VFXAction.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::LoseHP(LoseHPAction::new(p, p, 6)));
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, p, magic, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:50-57). The description change is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:60-62): the constructor (`new`)
}
