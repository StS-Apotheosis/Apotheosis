//! Java: com/megacrit/cardcrawl/cards/colorless/Panacea.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::artifact_power;

/// `Panacea`.
pub struct Panacea;

/// The generated id the class registers under (`CardId::Panacea`).
pub const ID: CardId = CardId::Panacea;

// `new Panacea()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Panacea {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, ArtifactPower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35): `ApplyPowerAction(p, p, ArtifactPower(p, magicNumber), magicNumber)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        let pw = artifact_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
