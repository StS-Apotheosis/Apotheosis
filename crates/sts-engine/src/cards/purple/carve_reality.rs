//! Java: com/megacrit/cardcrawl/cards/purple/CarveReality.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CarveReality`.
pub struct CarveReality;

/// The generated id the class registers under (`CardId::CarveReality`).
pub const ID: CardId = CardId::CarveReality;

// `new CarveReality()` (:18-32): the constructor's values come from the jar dump (`CardDef`).
// `cardsToPreview = new Smite()` (:31) is display; `use` builds its own Smite from it.

impl CardClass for CarveReality {
    /// Everything it creates (DamageAction, MakeTempCardInHandAction, Smite) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        // AttackEffect.SLASH_HEAVY: cosmetic
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let mut preview = abstract_card::make_copy(CardId::Smite, &mut g.ids);
        let copy = abstract_card::make_stat_equivalent_copy_in(
            g,
            abstract_card::CardAt::Value(&mut preview),
        );
        let card = g.cards.push(copy);
        let a = MakeTempCardInHandAction::new(g, card, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
