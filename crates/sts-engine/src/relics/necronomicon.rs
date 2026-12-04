//! Java: com/megacrit/cardcrawl/relics/Necronomicon.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_card_queue_item, add_to_top};
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::{RelicClass, RelicData};
use crate::vfx::{self, card_manip::show_card_and_obtain_effect};

/// `Necronomicon`.
pub struct Necronomicon;

/// The generated id the class registers under (`RelicId::Necronomicon`).
pub const ID: RelicId = RelicId::Necronomicon;

crate::java_fields! {
    /// J:relics/Necronomicon.java:18
    pub struct Fields {
        activated: bool = "activated",
    }
}

// `new Necronomicon()` (:20-22): `Relic::make_copy` builds the object from the jar dump; its
// field initialiser is `new_data` below.

impl RelicClass for Necronomicon {
    /// Ported in full, its acquisition hooks too (track E); `checkTrigger` is display (below).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `activated = true` (:18).
    fn new_data() -> RelicData {
        RelicData::Necronomicon(Fields { activated: true })
    }

    /// `onUseCard(card, action)` (:54-76): the turn's first attack that cost 2 or more (paid,
    /// or X with 2 or more energy) is played again: a `makeSameInstanceOf` copy, its
    /// `applyPowers()`, `purgeOnUse`, into the card queue right behind the item being played
    /// (autoplayed, no energy). Unlike Double Tap's copy, it does not go to limbo, and the hook
    /// does not check `purgeOnUse` (the copy's own play finds `activated` false).
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, action: &mut UseCardAction) {
        let c = &g.cards[card];
        if c.card_type() == CardType::Attack
            && (c.cost_for_turn >= 2 && !c.free_to_play_once
                || c.cost == -1 && c.energy_on_use >= 2)
            && Self::f(g, i).activated
        {
            Self::f_mut(g, i).activated = false;
            // flash: cosmetic
            // `(AbstractMonster)action.target`: the UseCardAction's own `target`, which
            // `useCard` fills with the monster argument (never the player).
            let m = action.target.map(|t| {
                t.monster()
                    .expect("UseCardAction.target is an AbstractMonster")
            });
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            // `card.makeSameInstanceOf()` (:66): the played card's `makeCopy()` may write it (the
            // construction hook: Eviscerate's cost for the turn, before the energy is used).
            let tmp =
                abstract_card::make_same_instance_of_in(g, abstract_card::CardAt::Arena(card));
            let tmp = g.cards.push(tmp);
            // current_x/y, target_x/y: layout
            abstract_card::apply_powers(g, tmp);
            g.cards[tmp].purge_on_use = true;
            let energy_on_use = g.cards[card].energy_on_use;
            let item = CardQueueItem::new(tmp, m, energy_on_use, true, true);
            add_card_queue_item(g, item, true);
            // pulse = false: the glow
        }
    }

    /// `atTurnStart()` (:79-81): also at battle start (J:rooms/AbstractRoom.java:272).
    fn at_turn_start(g: &mut Game, i: usize) {
        Self::f_mut(g, i).activated = true;
    }

    /// `onEquip()` (:30-35): a `new Necronomicurse()` obtained through a `ShowCardAndObtainEffect`
    /// in `effectList` (its position is display); the sound, the description and
    /// `markCardAsSeen` are display and profile. A combat spec obtains its relics without
    /// `onEquip` (DESIGN §7.8 step 3, on both sides) and states the curse in its deck.
    fn on_equip(g: &mut Game, _i: usize) {
        let curse = abstract_card::make_copy(CardId::Necronomicurse, &mut g.ids);
        let c = g.cards.push(curse);
        let e = show_card_and_obtain_effect::new(g, c);
        vfx::add_to_effect_list(g, e);
    }

    /// `onUnequip()` (:38-51): the master deck's first Necronomicurse (`instanceof`) leaves it
    /// through `group.remove` (not `removeCard`: no `onMasterDeckChange`).
    fn on_unequip(g: &mut Game, _i: usize) {
        if let Some(k) = g
            .player
            .master_deck
            .iter()
            .position(|c| c.id == CardId::Necronomicurse)
        {
            card_group::master_deck_detach(g, k);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:25-27): text
    //   checkTrigger (:84-86): `activated`, read only by `AbstractCard.update` to pulse the relic
    //     while an attack is dragged (J:cards/AbstractCard.java:969-975), display
    //   makeCopy (:89-91): the constructor (`new`)
}
