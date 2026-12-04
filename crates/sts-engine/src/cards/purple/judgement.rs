//! Java: com/megacrit/cardcrawl/cards/purple/Judgement.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::judgement_action::JudgementAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Judgement`.
pub struct Judgement;

/// The generated id the class registers under (`CardId::Judgement`).
pub const ID: CardId = CardId::Judgement;

// `new Judgement()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Judgement {
    /// Everything it creates (VFXAction, WaitAction, JudgementAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-44).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :38 VFXAction(WeightyImpactEffect): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            // :39 WaitAction(0.8F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            // :40 VFXAction(GiantTextEffect)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let magic = g.cards[c].magic;
        let a = JudgementAction::new(m.map(Creature::Monster), magic);
        add_to_bottom(g, Action::Judgement(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
