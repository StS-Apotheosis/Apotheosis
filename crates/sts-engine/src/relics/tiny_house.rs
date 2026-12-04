//! Java: com/megacrit/cardcrawl/relics/TinyHouse.java
//!
//! A boss relic whose `onEquip` upgrades a random upgradable card (its shuffle on `miscRng`), adds
//! 5 max HP, puts 50 gold and a potion (on `miscRng`) into the room's rewards and opens the
//! labelled reward screen (whose `setupItemReward` adds a card reward outside a TreasureRoom or
//! RestRoom); SKIP is the overlay cancel button there (DESIGN §4.10 V33).

use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::helpers::potion_helper;
use crate::relics::RelicClass;
use crate::rng::{JavaUtilRandom, Stream, java_shuffle};
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;
use crate::{rng, site};

/// `TinyHouse`.
pub struct TinyHouse;

/// The generated id the class registers under (`RelicId::TinyHouse`).
pub const ID: RelicId = RelicId::TinyHouse;

// `new TinyHouse()` (:18-20): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for TinyHouse {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:28-59): the master deck's upgradable cards (`canUpgrade()`, deck order)
    /// shuffled with `new Random(miscRng.randomLong())` (drawn even for an empty list); the first
    /// is upgraded, with one card or more (Java upgrades only `get(0)` in both branches;
    /// `bottledCardUpgradeCheck` only rewrites a bottle's description, and the
    /// `ShowCardBrieflyEffect`'s copy and the shine are display); then `increaseMaxHp(5, true)`,
    /// `addGoldToRewards(50)`, `addPotionToRewards(PotionHelper.getRandomPotion(miscRng))`,
    /// `combatRewardScreen.open(DESCRIPTIONS[3])` and `rewardPopOutTimer = 0` (readiness).
    fn on_equip(g: &mut Game, _i: usize) {
        let mut upgradable_cards: Vec<usize> = (0..g.player.master_deck.len())
            .filter(|&k| abstract_card::can_upgrade(&g.player.master_deck[k]))
            .collect();
        let seed = rng!(g, MiscRng.random_long(), site!("TinyHouse#onEquip"));
        java_shuffle(&mut upgradable_cards, &mut JavaUtilRandom::new(seed));
        if !upgradable_cards.is_empty() {
            // size() == 1 and the else branch both upgrade `get(0)` alone.
            abstract_card::upgrade_in(g, abstract_card::CardAt::Master(upgradable_cards[0]));
            // bottledCardUpgradeCheck(get(0)) [and get(1)]: setDescriptionAfterLoading, text.
            // ShowCardBrieflyEffect(makeStatEquivalentCopy), UpgradeShineEffect: display.
        }
        creature::increase_max_hp(g, Creature::Player, 5, true);
        abstract_room::add_gold_to_rewards(g, 50);
        let p = potion_helper::get_random_potion_on(g, Stream::MiscRng);
        abstract_room::add_potion_object_to_rewards(g, p);
        combat_reward_screen::open_labelled(g);
        // getCurrRoom().rewardPopOutTimer = 0.0F: readiness only
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:23-25): text
    //   makeCopy (:62-64): the constructor (`new`)
}
