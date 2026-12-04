//! Java: com/megacrit/cardcrawl/helpers/PotionHelper.java — the potion pool of the run's class
//! (`potions` after `initialize(chosenClass)`), its rarity chances, and `getRandomPotion()`, which
//! `AbstractDungeon.returnRandomPotion` (Entropic Brew) draws through.

use crate::game::Game;
use crate::generated::ids::PotionId;
#[cfg(test)]
use crate::generated::pools::POTION_POOL;
use crate::potions::{self, Potion};
use crate::{rng, site};

/// `POTION_COMMON_CHANCE` (:58): a `public static int` that nothing writes.
pub const POTION_COMMON_CHANCE: i32 = 65;

/// `POTION_UNCOMMON_CHANCE` (:59): a `public static int` that nothing writes.
pub const POTION_UNCOMMON_CHANCE: i32 = 25;

/// `potions` (:57) as `initialize(chosenClass)` (:61-64) leaves it: `getPotions(class, false)`
/// (:79-149), the class's three potions, then the 30 shared ones (the jar dump: the Ironclad's
/// is `generated::pools::POTION_POOL`, each class's `PlayerClass::pools().potion_pool`). The
/// dungeon constructor builds it (`initializePotions`,
/// J:dungeons/AbstractDungeon.java:275, 321, 1186-1188; [`initialize`]) and nothing changes it
/// afterwards, except the O9 mask point at `BlightHelper.initialize` (DESIGN §7.8), which drops
/// the potions a run's mask turns off (`Game::potion_pool`). A scenario holds the full pool: the
/// oracle's `scenario` filters only the card pools (protocol.md §4.3.1), and
/// `masked:implemented` allows every entry of the Ironclad's anyway, since every class in it is
/// ported (`tests::every_pool_potion_is_ported`).
pub fn potions(g: &Game) -> &[PotionId] {
    &g.potion_pool
}

/// `initialize(chosenClass)` (:61-64, called with `player.chosenClass`,
/// J:dungeons/AbstractDungeon.java:1187): `potions` rebuilt as `getPotions(class, false)` lists
/// them (the generated per-class pool).
pub fn initialize(g: &mut Game) {
    g.potion_pool.clear();
    g.potion_pool
        .extend_from_slice(g.player.class.pools().potion_pool);
}

/// `getRandomPotion()` (:156-159): `potionRng.random(potions.size() - 1)` picks a key, and
/// `getPotion(key)` (:165-243) builds a new potion of that class ([`potions::new`]).
pub fn get_random_potion(g: &mut Game) -> Potion {
    let n = g.potion_pool.len() as i32;
    let k = rng!(
        g,
        PotionRng.random(n - 1),
        site!("PotionHelper#getRandomPotion")
    );
    potions::new(g.potion_pool[k as usize])
}

/// `getRandomPotion(rng)` (:151-154): the same pick on another stream (Tiny House's on
/// `miscRng`).
pub fn get_random_potion_on(g: &mut Game, stream: crate::rng::Stream) -> Potion {
    let n = g.potion_pool.len() as i32;
    let k = crate::draw::random(g, stream, n - 1, site!("PotionHelper#getRandomPotion"));
    potions::new(g.potion_pool[k as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PotionRarity;

    /// Every class Entropic Brew can draw is ported, so an obtained potion never stops the
    /// episode under Exact content and `masked:implemented` allows the whole pool.
    #[test]
    fn every_pool_potion_is_ported() {
        assert_eq!(POTION_POOL.len(), 33);
        for &p in POTION_POOL {
            assert!(potions::is_implemented(p), "{p:?}");
        }
    }

    /// The Fruit Juice spam check names a RARE pool potion (J:potions/FruitJuice.java:16), and
    /// every rarity `returnRandomPotion` asks for has a pool potion, so its loops end.
    #[test]
    fn every_rarity_is_in_the_pool() {
        assert_eq!(PotionId::FruitJuice.def().rarity, PotionRarity::Rare);
        assert!(POTION_POOL.contains(&PotionId::FruitJuice));
        for r in [
            PotionRarity::Common,
            PotionRarity::Uncommon,
            PotionRarity::Rare,
        ] {
            let n = POTION_POOL.iter().filter(|p| p.def().rarity == r).count();
            let rare_other = r != PotionRarity::Rare || n > 1;
            assert!(n > 0 && rare_other, "{r:?}: {n}");
        }
    }
}
