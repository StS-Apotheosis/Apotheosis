//! Java: com/megacrit/cardcrawl/relics/MoltenEgg2.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MoltenEgg2`.
pub struct MoltenEgg2;

/// The generated id the class registers under (`RelicId::MoltenEgg2`).
pub const ID: RelicId = RelicId::MoltenEgg2;

// `new MoltenEgg2()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MoltenEgg2 {
    /// Every override is ported (`onEquip`, `onPreviewObtainCard`, `onObtainCard`,
    /// `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:21-29): the cards of every card reward on the combat reward screen
    /// (`reward.cards != null`: the CARD items) through `onPreviewObtainCard`, so an egg obtained
    /// on a reward screen upgrades the cards still offered there.
    fn on_equip(g: &mut Game, i: usize) {
        let mut k = 0;
        while k < g.ui.combat_reward.rewards.len() {
            let mut n = 0;
            while n < g.ui.combat_reward.rewards[k].cards.len() {
                let c = g.ui.combat_reward.rewards[k].cards[n];
                Self::on_preview_obtain_card(g, i, c);
                n += 1;
            }
            k += 1;
        }
    }

    /// `onPreviewObtainCard(c)` (:32-34): `onObtainCard(c)`.
    fn on_preview_obtain_card(g: &mut Game, i: usize, c: CardRef) {
        Self::on_obtain_card(g, i, c);
    }

    /// `onObtainCard(c)` (:37-41): a ATTACK that can upgrade (`canUpgrade()`) and is not
    /// upgraded is upgraded.
    fn on_obtain_card(g: &mut Game, _i: usize, c: CardRef) {
        let card = &g.cards[c];
        if card.card_type() == CardType::Attack
            && abstract_card::can_upgrade(card)
            && !card.upgraded
        {
            abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
        }
    }

    /// `canSpawn()` (:44-46): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:49-51): the constructor (`new`)
}
