//! Java: com/megacrit/cardcrawl/cards/colorless/DarkShackles.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::generated::ids::PowerId;
use crate::monsters::MonRef;
use crate::powers::{gain_strength_power, strength_power};

/// `DarkShackles`.
pub struct DarkShackles;

/// The generated id the class registers under (`CardId::DarkShackles`).
pub const ID: CardId = CardId::DarkShackles;

// `new DarkShackles()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DarkShackles {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, StrengthPower,
    /// GainStrengthPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-39): the target loses `magicNumber` Strength (`-magicNumber`, a Java int
    /// negation), and, without Artifact when the card is used, gets it back at the end of its turn
    /// (GainStrengthPower, "Shackled").
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let target = m.map(Creature::Monster);
        let owner = target.expect("Dark Shackles targets an enemy");
        let pw = strength_power::new(owner, magic.wrapping_neg());
        let a = ApplyPowerAction::new(g, target, p, pw, magic.wrapping_neg());
        add_to_bottom(g, Action::ApplyPower(a));
        if m.is_some() && !has_power(g, owner, PowerId::Artifact) {
            let pw = gain_strength_power::new(owner, magic);
            let a = ApplyPowerAction::new(g, target, p, pw, magic);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 6);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
