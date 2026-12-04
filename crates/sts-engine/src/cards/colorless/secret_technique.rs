//! Java: com/megacrit/cardcrawl/cards/colorless/SecretTechnique.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::skill_from_deck_to_hand_action::SkillFromDeckToHandAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SecretTechnique`.
pub struct SecretTechnique;

/// The generated id the class registers under (`CardId::SecretTechnique`).
pub const ID: CardId = CardId::SecretTechnique;

// `new SecretTechnique()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SecretTechnique {
    /// Ported in full (M3 track X): everything it creates (SkillFromDeckToHandAction and its grid)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32): `SkillFromDeckToHandAction(1)`.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(
            g,
            Action::SkillFromDeckToHand(SkillFromDeckToHandAction::new(1)),
        );
    }

    /// `canUse(p, m)` (:35-55): the base rule, and a skill in the draw pile (a scan of the
    /// whole pile; `cantUseMessage` is text).
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        let can_use = abstract_card::can_use_base(g, c, m);
        if !can_use {
            return false;
        }
        let mut has_skill = false;
        for &d in &g.player.draw {
            if g.cards[d].card_type() == CardType::Skill {
                has_skill = true;
            }
        }
        if !has_skill {
            return false;
        }
        can_use
    }

    /// `upgrade()` (:58-65).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.exhaust = false;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:68-70): the constructor (`new`)
}
