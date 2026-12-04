//! Java: com/megacrit/cardcrawl/cards/green/Alchemize.java

use crate::actions::Action;
use crate::actions::common::obtain_potion_action::ObtainPotionAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Alchemize`.
pub struct Alchemize;

/// The generated id the class registers under (`CardId::Venomology`).
pub const ID: CardId = CardId::Venomology;

// `new Alchemize()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Alchemize {
    /// Everything it creates (ObtainPotionAction) is ported; the potion it rolls may be a
    /// stub, which stops the episode at its use.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ObtainPotionAction(AbstractDungeon.returnRandomPotion(true))` at
    /// the bottom: the potion is rolled now on `potionRng` (no Fruit Juice), as Entropic Brew's
    /// in-combat rolls are, and obtained when the action runs. A potion whose class is a stub
    /// stops the episode at its use (`potions::use_`).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = abstract_dungeon::return_random_potion(g, true);
        add_to_bottom(g, Action::ObtainPotion(ObtainPotionAction::new(p)));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
