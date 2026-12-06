//! Java: com/megacrit/cardcrawl/helpers/CardLibrary.java — `getCopy(key, upgradeTime, misc)`,
//! `getCard(key).makeCopy()`, `getCurse` and `getAnyColorCard(type, rarity)`.

use crate::cards::{Card, IdGen, abstract_card};
use crate::characters::abstract_player::Player;
use crate::game::Game;
use crate::generated::enums::{CardRarity, CardTags, CardType};
use crate::generated::ids::CardId;
use crate::generated::pools;
use crate::{rng, site};

/// `getCard(key).makeCopy()` (`getCopy(key)`, :986-988): `makeCopy()` on the library's instance
/// of the card, whose `new <Card>()` reads the game ([`abstract_card::on_construct`]: ForceField's
/// costs, Shiv's Accuracy). The library's instances are constructed once and never changed (the
/// combat card pools hold the same instances), so the instance is a freshly constructed card,
/// built here outside the game's object ids: it is no game object (Eviscerate's `makeCopy()`
/// writes its receiver, the library's instance, which nothing reads).
pub fn get_card_make_copy_in(g: &mut Game, id: CardId) -> Card {
    let mut c = get_card_make_copy_detached(&g.player, id, &mut g.ids);
    abstract_card::on_construct(g, &mut c);
    c
}

/// [`get_card_make_copy_in`] without the constructor's reads of the game: for a card built
/// before the game it joins has a combat (a spec's deck, `getCopy` of a save's cards), where they
/// read nothing (no power is held and no card has been played), and the tests.
pub fn get_card_make_copy_detached(p: &Player, id: CardId, ids: &mut IdGen) -> Card {
    let instance = abstract_card::make_copy(id, &mut IdGen::default());
    abstract_card::make_copy_of_detached(p, &instance, ids)
}

/// `getCopy(key, upgradeTime, misc)` (:955-984). Ids are validated before (an unknown key would
/// silently become Madness in Java; the SetupOp refuses it instead).
pub fn get_copy(p: &Player, id: CardId, upgrade_time: i32, misc: i32, ids: &mut IdGen) -> Card {
    let mut c = get_card_make_copy_detached(p, id, ids);
    for _ in 0..upgrade_time {
        abstract_card::upgrade(&mut c);
    }
    c.misc = misc;
    if misc != 0 {
        // :970-974; initializeDescription: text.
        if id == CardId::GeneticAlgorithm {
            c.block = misc;
            c.base_block = misc;
        }
        if id == CardId::RitualDagger {
            c.damage = misc;
            c.base_damage = misc;
        }
    }
    c
}

/// `CardLibrary.getCurse()` (:1028-1041): the `curses` map's entries (the generated HashMap
/// order, `pools::hash_order::CARD_LIBRARY_CURSES`) minus Ascender's Bane, Necronomicurse, Curse
/// of the Bell and Pride, one picked on `cardRng.random(0, size - 1)` (the library instance's id;
/// the caller makes the copy).
pub fn get_curse(g: &mut Game) -> CardId {
    // Counted, not collected: no allocation (the determinizer's Match and Keep re-roll).
    let n = curses().count();
    let k = rng!(
        g,
        CardRng.random_range(0, n as i32 - 1),
        site!("CardLibrary#getCurse")
    );
    curses().nth(k as usize).expect("k below the count")
}

/// The curses [`get_curse`] draws from, in its order.
pub fn curses() -> impl Iterator<Item = CardId> {
    pools::hash_order::CARD_LIBRARY_CURSES
        .iter()
        .copied()
        .filter(|id| {
            !matches!(
                id,
                CardId::AscendersBane
                    | CardId::Necronomicurse
                    | CardId::CurseOfTheBell
                    | CardId::Pride
            )
        })
}

/// `CardLibrary.getCurse(prohibitedCard, rng)` (:1043-1057): as [`get_curse`] without the
/// prohibited card's id, on `rng`.
pub fn get_curse_prohibited(g: &mut Game, prohibited: CardId, stream: rng::Stream) -> CardId {
    let list: Vec<CardId> = pools::hash_order::CARD_LIBRARY_CURSES
        .iter()
        .copied()
        .filter(|&id| {
            id != prohibited
                && !matches!(
                    id,
                    CardId::Necronomicurse
                        | CardId::AscendersBane
                        | CardId::CurseOfTheBell
                        | CardId::Pride
                )
        })
        .collect();
    let k = crate::draw::random_range(
        g,
        stream,
        0,
        list.len() as i32 - 1,
        site!("CardLibrary#getCurse"),
    );
    list[k as usize]
}

/// The filter of `getAnyColorCard(type, rarity)` (:1092-1097) on one entry of `cards`: the
/// rarity, no HEALING tag, not a CURSE, not a STATUS, the type. The last clause,
/// `!UnlockTracker.isCardLocked(key) || Settings.treatEverythingAsUnlocked()`, is true for every
/// card: the pinned profile has no locked card (the oracle refuses to boot otherwise,
/// `java/oracle/src/sts/oracle/Boot.java`: `require(UnlockTracker.lockedCards.isEmpty(), …)`).
fn any_color_keeps(id: CardId, ty: CardType, rarity: CardRarity) -> bool {
    let d = id.def();
    d.rarity == rarity
        && !d.base.has_tag(CardTags::Healing)
        && d.card_type != CardType::Curse
        && d.card_type != CardType::Status
        && d.card_type == ty
}

/// The cards `getAnyColorCard(type, rarity)` puts in its group (:1089-1100), in the order of the
/// walk over `cards.entrySet()` (the generated `HashMap` order,
/// `pools::hash_order::CARD_LIBRARY`): every class's cards and the colorless ones. **No O9 mask
/// applies:** a mask filters the dungeon's pools where the dungeon is built (DESIGN §7.8;
/// `O9.filterCardPools`), never `CardLibrary.cards`, on either side.
pub fn any_color_cards(ty: CardType, rarity: CardRarity) -> impl Iterator<Item = CardId> {
    pools::hash_order::CARD_LIBRARY
        .iter()
        .copied()
        .filter(move |&id| any_color_keeps(id, ty, rarity))
}

/// `CardLibrary.getAnyColorCard(type, rarity)` (:1088-1104): the library instance's id (the
/// caller makes the copy), `None` for Java's null. Statement for statement:
/// - :1089-1100 the group ([`any_color_cards`]);
/// - :1102 `anyCard.shuffle(AbstractDungeon.cardRandomRng)` (J:cards/CardGroup.java:623-625):
///   `Collections.shuffle(group, new java.util.Random(rng.randomLong()))`. The argument is
///   evaluated whatever the group holds, so **`cardRandomRng` moves once per call**, an empty
///   group included. The permutation itself is not made: the next statement sorts the group by
///   a total order, so nothing can read it (the test
///   `the_pick_is_the_literal_shuffle_then_sort` makes it and compares);
/// - :1103 `anyCard.getRandomCard(true, rarity)` (J:cards/CardGroup.java:561-577): the group's
///   cards of `rarity` (all of them: the walk kept that rarity alone), `Collections.sort`ed by
///   `AbstractCard.compareTo` (J:cards/AbstractCard.java:3148-3150: `cardID.compareTo`, the
///   generated `sort_rank`, the jar's own sort of the library's instances; the ids are distinct
///   map keys, so the order is total and neither the map's order nor the shuffle decides the
///   pick), then one **`cardRng.random(size - 1)`**: the reward stream, here drawn inside a
///   combat. An empty list logs and returns null with no draw (`None`).
///
/// The list is counted, not built (no allocation). The result is not gated: the caller owns the
/// content gate of what it makes (`abstract_card::content_gate`, `docs/PORTING.md` step 7).
/// The sibling `getAnyColorCard(rarity)` (:1106-1120, Prismatic Shard's rewards) is not ported
/// (R-SHARD; `abstract_dungeon::get_reward_cards` stops there).
pub fn get_any_color_card(g: &mut Game, ty: CardType, rarity: CardRarity) -> Option<CardId> {
    rng!(g, CardRandomRng.random_long(), site!("CardGroup#shuffle"));
    let n = any_color_cards(ty, rarity).count() as i32;
    if n == 0 {
        // logger.info("ERROR: No cards left for type: …")
        return None;
    }
    let k = rng!(g, CardRng.random(n - 1), site!("CardGroup#getRandomCard")) as usize;
    any_color_cards(ty, rarity).find(|&c| {
        let rank = c.def().sort_rank;
        any_color_cards(ty, rarity)
            .filter(|&o| o.def().sort_rank < rank)
            .count()
            == k
    })
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:helpers/CardLibrary.java:1088-1104, J:cards/CardGroup.java:561-577,
    //! 623-625): `getAnyColorCard(type, rarity)`'s streams and its pick.

    use super::*;
    use crate::generated::enums::CardColor;
    use crate::generated::ids::EncounterId;
    use crate::rng::{JavaUtilRandom, Stream, java_shuffle};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// How many attacks of each rarity the library holds for the pick (common, uncommon, rare).
    const ANY_COLOR_ATTACKS: [usize; 3] = [43, 48, 15];

    const RARITIES: [CardRarity; 3] = [CardRarity::Common, CardRarity::Uncommon, CardRarity::Rare];

    fn game(seed: i64) -> Game {
        let spec = CombatSpec::ironclad_starter(seed, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// The Java statements as written, the shuffle's permutation made: the group in the map's
    /// order, `Collections.shuffle` on a `java.util.Random` seeded with the stream's
    /// `randomLong()`, the rarity filter, `Collections.sort` (stable, by `cardID`), the index
    /// from `cardRng`.
    fn literal(g: &mut Game, ty: CardType, rarity: CardRarity) -> Option<CardId> {
        let mut any_card: Vec<CardId> = Vec::new();
        for &c in pools::hash_order::CARD_LIBRARY {
            let d = c.def();
            if d.rarity == rarity
                && !d.base.has_tag(CardTags::Healing)
                && d.card_type != CardType::Curse
                && d.card_type != CardType::Status
                && d.card_type == ty
            {
                any_card.push(c);
            }
        }
        let seed = g.rng.get_mut(Stream::CardRandomRng).random_long();
        java_shuffle(&mut any_card, &mut JavaUtilRandom::new(seed));
        let mut tmp: Vec<CardId> = any_card
            .into_iter()
            .filter(|c| c.def().rarity == rarity)
            .collect();
        if tmp.is_empty() {
            return None;
        }
        tmp.sort_by_key(|c| c.def().sort_rank);
        let k = g.rng.get_mut(Stream::CardRng).random(tmp.len() as i32 - 1);
        Some(tmp[k as usize])
    }

    #[test]
    fn the_pick_is_the_literal_shuffle_then_sort() {
        let types = [CardType::Attack, CardType::Skill, CardType::Power];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let mut a = game(seed);
            let mut b = a.clone();
            for _ in 0..30 {
                for ty in types {
                    for rarity in RARITIES {
                        let x = get_any_color_card(&mut a, ty, rarity);
                        let y = literal(&mut b, ty, rarity);
                        assert_eq!(x, y, "{ty:?} {rarity:?} seed {seed}");
                        assert_eq!(a.rng, b.rng);
                        if ty == CardType::Attack {
                            seen.insert(x.unwrap());
                        }
                    }
                }
            }
        }
        // Every attack of the three lists came up: the index reaches both ends of each.
        let all: usize = RARITIES
            .iter()
            .map(|&r| any_color_cards(CardType::Attack, r).count())
            .sum();
        assert_eq!(seen.len(), all);
    }

    #[test]
    fn each_call_moves_card_random_rng_once_and_card_rng_once() {
        let mut g = game(7);
        for rarity in RARITIES {
            let random = g.rng.get(Stream::CardRandomRng).counter;
            let card = g.rng.get(Stream::CardRng).counter;
            let others = g.rng.clone();
            let c = get_any_color_card(&mut g, CardType::Attack, rarity).unwrap();
            assert_eq!(c.def().rarity, rarity);
            assert_eq!(c.def().card_type, CardType::Attack);
            assert_eq!(g.rng.get(Stream::CardRandomRng).counter, random + 1);
            assert_eq!(g.rng.get(Stream::CardRng).counter, card + 1);
            for s in Stream::ALL {
                if s != Stream::CardRandomRng && s != Stream::CardRng {
                    assert_eq!(g.rng.get(s), others.get(s), "{s:?}");
                }
            }
        }
    }

    /// An empty group (no card passes the filter for a CURSE: :1094): the shuffle still draws its
    /// seed (`rng.randomLong()` is `Collections.shuffle`'s argument), `getRandomCard` returns
    /// null before its draw (J:cards/CardGroup.java:570-572).
    #[test]
    fn an_empty_group_moves_card_random_rng_alone() {
        let mut g = game(7);
        let random = g.rng.get(Stream::CardRandomRng).counter;
        let card = *g.rng.get(Stream::CardRng);
        assert_eq!(
            get_any_color_card(&mut g, CardType::Curse, CardRarity::Curse),
            None
        );
        assert_eq!(g.rng.get(Stream::CardRandomRng).counter, random + 1);
        assert_eq!(*g.rng.get(Stream::CardRng), card);
    }

    /// What the walk keeps for an ATTACK (Foreign Influence's lists): every colour and the
    /// colorless cards, no HEALING card (Feed and Reaper: the two HEALING attacks of the three
    /// rarities), no BASIC or SPECIAL rarity (the Strikes, Shiv, Smite, Ritual Dagger, Bite),
    /// and enough distinct cards for the caller's loop to three distinct ids. **Hand of Greed is
    /// kept** (a colorless RARE attack with no HEALING tag, J:cards/colorless/HandOfGreed.java:
    /// 14-30): the one card of the lists whose kill outlives the combat (`free_kill`'s
    /// `kill_effect`).
    #[test]
    fn the_attack_lists_hold_every_colour_and_no_healing_card() {
        let mut ids = std::collections::BTreeSet::new();
        for rarity in RARITIES {
            let list: Vec<CardId> = any_color_cards(CardType::Attack, rarity).collect();
            assert!(list.len() >= 3, "{rarity:?}");
            for c in &list {
                assert!(ids.insert(*c), "{c:?} twice");
            }
            for color in [
                CardColor::Red,
                CardColor::Green,
                CardColor::Blue,
                CardColor::Purple,
            ] {
                assert!(
                    list.iter().any(|c| c.def().color == color),
                    "{rarity:?} {color:?}"
                );
            }
        }
        for c in [
            CardId::Feed,
            CardId::Reaper,
            CardId::StrikeR,
            CardId::Shiv,
            CardId::Smite,
            CardId::RitualDagger,
            CardId::Bite,
        ] {
            assert!(!ids.contains(&c), "{c:?}");
        }
        for c in [
            CardId::HandOfGreed,
            CardId::Bludgeon,
            CardId::Eviscerate,
            CardId::ThunderStrike,
            CardId::Brilliance,
            CardId::FlashOfSteel,
            CardId::MindBlast,
        ] {
            assert!(ids.contains(&c), "{c:?}");
        }
        // The sizes the three `cardRng.random(size - 1)` draws see (the lockstep's RNG records
        // carry `size - 1` as the call's argument, so the jar agrees wherever a campaign is
        // clean).
        let sizes = RARITIES.map(|r| any_color_cards(CardType::Attack, r).count());
        assert_eq!(sizes, ANY_COLOR_ATTACKS, "common, uncommon, rare");
        // The library's own count of what the filter can keep: every card of the three rarities
        // that is an attack, less the HEALING ones.
        let want = CardId::ALL
            .iter()
            .filter(|c| {
                pools::hash_order::CARD_LIBRARY.contains(c)
                    && c.def().card_type == CardType::Attack
                    && RARITIES.contains(&c.def().rarity)
                    && !c.def().base.has_tag(CardTags::Healing)
            })
            .count();
        assert_eq!(ids.len(), want);
    }
}
