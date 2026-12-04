//! Java: com/megacrit/cardcrawl/cards/red/Feed.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::feed_action::FeedAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Feed`.
pub struct Feed;

/// The generated id the class registers under (`CardId::Feed`).
pub const ID: CardId = CardId::Feed;

// `new Feed()` (:19-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Feed {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:39-45).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // VFXAction(BiteEffect, 0.3F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = FeedAction::new(m.map(Creature::Monster), info, card.magic);
        add_to_bottom(g, Action::Feed(a));
    }

    /// `upgrade()` (:48-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
