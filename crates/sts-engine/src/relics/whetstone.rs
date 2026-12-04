//! Java: com/megacrit/cardcrawl/relics/Whetstone.java

use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::{rng, site};

/// `Whetstone`.
pub struct Whetstone;

/// The generated id the class registers under (`RelicId::Whetstone`).
pub const ID: RelicId = RelicId::Whetstone;

// `new Whetstone()` (:16-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Whetstone {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:26-66): the master deck's ATTACK cards that can upgrade (`canUpgrade()`, deck
    /// order) shuffled with `new Random(miscRng.randomLong())` (drawn even for an empty list);
    /// the first one, or the first two, upgraded. `bottledCardUpgradeCheck` only rewrites a
    /// bottle's description; the `ShowCardBrieflyEffect` copies and the shine are display.
    fn on_equip(g: &mut Game, _i: usize) {
        let mut upgradable_cards: Vec<usize> = (0..g.player.master_deck.len())
            .filter(|&k| {
                let c = &g.player.master_deck[k];
                abstract_card::can_upgrade(c) && c.card_type() == CardType::Attack
            })
            .collect();
        let seed = rng!(g, MiscRng.random_long(), site!("Whetstone#onEquip"));
        java_shuffle(&mut upgradable_cards, &mut JavaUtilRandom::new(seed));
        if !upgradable_cards.is_empty() {
            if upgradable_cards.len() == 1 {
                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(upgradable_cards[0]));
            } else {
                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(upgradable_cards[0]));
                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(upgradable_cards[1]));
            }
            // bottledCardUpgradeCheck(...): setDescriptionAfterLoading, text.
            // ShowCardBrieflyEffect(makeStatEquivalentCopy), UpgradeShineEffect: display.
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:69-71): the constructor (`new`)
}
