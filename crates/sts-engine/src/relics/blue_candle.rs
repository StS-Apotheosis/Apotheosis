//! Java: com/megacrit/cardcrawl/relics/BlueCandle.java
//!
//! Its other effect is a core site: a curse is playable with the relic
//! (`AbstractCard.canUse`, J:cards/AbstractCard.java:949; `abstract_card::can_use_base`).

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BlueCandle`.
pub struct BlueCandle;

/// The generated id the class registers under (`RelicId::BlueCandle`).
pub const ID: RelicId = RelicId::BlueCandle;

// `new BlueCandle()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for BlueCandle {
    /// Everything it creates (LoseHPAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:28-35): a played curse costs 1 HP and exhausts, through the
    /// card's `exhaust` and the action's `exhaustCard` (the action is under construction).
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Curse {
            // getRelic("Blue Candle").flash(): cosmetic
            // AttackEffect.FIRE: cosmetic
            let p = Some(Creature::Player);
            add_to_bottom(g, Action::LoseHP(LoseHPAction::new(p, p, 1)));
            g.cards[card].exhaust = true;
            action.exhaust_card = true;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:23-25): the constructor (`new`)
}
