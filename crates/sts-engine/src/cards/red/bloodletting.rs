//! Java: com/megacrit/cardcrawl/cards/red/Bloodletting.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Bloodletting`.
pub struct Bloodletting;

/// The generated id the class registers under (`CardId::Bloodletting`).
pub const ID: CardId = CardId::Bloodletting;

// `new Bloodletting()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Bloodletting {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35): lose 3 HP (a literal, not `magicNumber`), gain `magicNumber`
    /// energy.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::LoseHP(LoseHPAction::new(p, p, 3)));
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(magic)));
    }

    /// `upgrade()` (:38-45). The description change is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
