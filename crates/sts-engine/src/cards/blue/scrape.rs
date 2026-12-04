//! Java: com/megacrit/cardcrawl/cards/blue/Scrape.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::scrape_follow_up_action::ScrapeFollowUpAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Scrape`.
pub struct Scrape;

/// The generated id the class registers under (`CardId::Scrape`).
pub const ID: CardId = CardId::Scrape;

// `new Scrape()` (:20-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Scrape {
    /// Everything it creates (VFXAction, a cosmetic slot; DamageAction; DrawCardAction; ScrapeFollowUpAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-45).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        if m.is_some() {
            // VFXAction(new ScrapeEffect(..), 0.1F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let target = m.map(Creature::Monster);
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // `new DrawCardAction(magicNumber, new ScrapeFollowUpAction())`: clearDrawHistory true.
        let follow = Box::new(Action::ScrapeFollowUp(ScrapeFollowUpAction::new()));
        let a = DrawCardAction::with_follow_up(g, magic, Some(follow), true);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:48-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_damage(card, 3);
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
