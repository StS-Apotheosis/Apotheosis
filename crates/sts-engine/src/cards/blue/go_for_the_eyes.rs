//! Java: com/megacrit/cardcrawl/cards/blue/GoForTheEyes.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::defect::for_the_eyes_action::ForTheEyesAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `GoForTheEyes`.
pub struct GoForTheEyes;

/// The generated id the class registers under (`CardId::GoForTheEyes`).
pub const ID: CardId = CardId::GoForTheEyes;

// `new GoForTheEyes()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for GoForTheEyes {
    /// Everything it creates (DamageAction, ForTheEyesAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let target = m.map(Creature::Monster);
        // :37, attackEffect SLASH_DIAGONAL: cosmetic
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38
        let a = ForTheEyesAction::new(magic, target);
        add_to_bottom(g, Action::ForTheEyes(a));
    }

    /// `upgrade()` (:54-60).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:42-51): card glow (rendering)
    //   makeCopy (:63-65): the constructor (`new`)
}
