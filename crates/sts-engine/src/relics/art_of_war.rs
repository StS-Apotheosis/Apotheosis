//! Java: com/megacrit/cardcrawl/relics/ArtOfWar.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `ArtOfWar`.
pub struct ArtOfWar;

/// The generated id the class registers under (`RelicId::ArtOfWar`).
pub const ID: RelicId = RelicId::ArtOfWar;

crate::java_fields! {
    /// J:relics/ArtOfWar.java:13-14
    pub struct Fields {
        gain_energy_next: bool = "gainEnergyNext",
        first_turn: bool = "firstTurn",
    }
}

// `new ArtOfWar()` (:16-19): `Relic::make_copy` builds the object from the jar dump; its field
// initialisers are `new_data` below. `this.pulse = false` there, and every `pulse` write and
// `beginPulse()` below, feed the glow only (`Relic::pulse`).

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:26-28)

impl RelicClass for ArtOfWar {
    /// Everything it creates (RelicAboveCreatureAction, GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `gainEnergyNext = false`, `firstTurn = false` (:13-14).
    fn new_data() -> RelicData {
        RelicData::ArtOfWar(Fields {
            gain_energy_next: false,
            first_turn: false,
        })
    }

    /// `atPreBattle()` (:39-47).
    fn at_pre_battle(g: &mut Game, i: usize) {
        // flash: cosmetic
        let f = Self::f_mut(g, i);
        f.first_turn = true;
        f.gain_energy_next = true;
        // `if (!pulse) { beginPulse(); pulse = true; }`: the glow
    }

    /// `atTurnStart()` (:50-61): also at battle start (J:rooms/AbstractRoom.java:272), where
    /// `firstTurn` (set by `atPreBattle`) skips the energy.
    fn at_turn_start(g: &mut Game, i: usize) {
        // beginPulse(), pulse = true: the glow
        let f = Self::f(g, i);
        if f.gain_energy_next && !f.first_turn {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
        let f = Self::f_mut(g, i);
        f.first_turn = false;
        f.gain_energy_next = true;
    }

    /// `onUseCard(card, action)` (:64-69).
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            Self::f_mut(g, i).gain_energy_next = false;
            // pulse = false: the glow
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:22-24): text
    //   updateDescription (:31-36): text
    //   onVictory (:72-74): `pulse = false`, the glow only
    //   makeCopy (:77-79): the constructor (`new`)
}
