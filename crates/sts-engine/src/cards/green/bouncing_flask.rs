//! Java: com/megacrit/cardcrawl/cards/green/BouncingFlask.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::bouncing_flask_action::BouncingFlaskAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::{MonRef, monster_group};

/// `BouncingFlask`.
pub struct BouncingFlask;

/// The generated id the class registers under (`CardId::BouncingFlask`).
pub const ID: CardId = CardId::BouncingFlask;

// `new BouncingFlask()` (:17-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BouncingFlask {
    /// Everything it creates (BouncingFlaskAction, a cosmetic slot) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-41).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // :35, `getRandomMonster(null, true, cardRandomRng)`: one draw of the card-random stream.
        let random_monster = monster_group::get_random_monster_card_random(g, None, true);
        // :36-38, `VFXAction(PotionBounceEffect, 0.4F)`: a queue slot, no logic.
        if random_monster.is_some() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :40
        let a = BouncingFlaskAction::new(random_monster.map(Creature::Monster), 3, magic);
        add_to_bottom(g, Action::BouncingFlask(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
