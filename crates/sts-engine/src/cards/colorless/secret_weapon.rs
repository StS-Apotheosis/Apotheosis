//! Java: com/megacrit/cardcrawl/cards/colorless/SecretWeapon.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::attack_from_deck_to_hand_action::AttackFromDeckToHandAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SecretWeapon`.
pub struct SecretWeapon;

/// The generated id the class registers under (`CardId::SecretWeapon`).
pub const ID: CardId = CardId::SecretWeapon;

// `new SecretWeapon()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SecretWeapon {
    /// Ported in full (M3 track X): everything it creates (AttackFromDeckToHandAction and its grid)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32): `AttackFromDeckToHandAction(1)`.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(
            g,
            Action::AttackFromDeckToHand(AttackFromDeckToHandAction::new(1)),
        );
    }

    /// `canUse(p, m)` (:35-55): the base rule, and a attack in the draw pile (a scan of the
    /// whole pile; `cantUseMessage` is text).
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        let can_use = abstract_card::can_use_base(g, c, m);
        if !can_use {
            return false;
        }
        let mut has_attack = false;
        for &d in &g.player.draw {
            if g.cards[d].card_type() == CardType::Attack {
                has_attack = true;
            }
        }
        if !has_attack {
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
