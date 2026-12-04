//! Java: (none; M1 plan `docs/research/2026-09-27-m1-plan.md` Decision 17) — the named content
//! lists of M1, so `tests/it/common`, `sts-diff` (`@act1-weak`, `@m1`), `xtask determinism` and
//! the env tests share one definition. Callers resolve a list against what is ported at run time
//! ([`implemented_encounters`]); the lists themselves never change with porting progress.
//!
//! Also `sts-diff`'s `@implemented` ([`implemented_cards`], [`implemented_relics`],
//! [`all_implemented_encounters`], and `--potions`' [`implemented_potions`]): everything the
//! engine implements at run time, less the quarantine lists ([`QUARANTINE_CARDS`], …) and the
//! cards outside the project's scope ([`OUT_OF_SCOPE_CARDS`]). The merge gate's and
//! `scripts/verify-all`'s broad campaigns run over it, so content from different batches meets
//! there.

use crate::cards::abstract_card;
use crate::generated::enums::{CardColor, PlayerClass};
use crate::generated::ids::{CardId, EncounterId, MonsterId, PotionId, RelicId};
use crate::helpers::monster_helper;
use crate::{potions, relics};

/// Exordium's weak-enemy pool, in `generateWeakEnemies` order
/// (`J:dungeons/Exordium.java:113-121`): the `act1_starter_weak` sampler's encounters.
pub const ACT1_WEAK: &[EncounterId] = &[
    EncounterId::Cultist,
    EncounterId::JawWorm,
    EncounterId::Louse2,
    EncounterId::SmallSlimes,
];

/// The 14 encounter keys M1 implements: M0's four, then the ten M1 adds (plan §0).
pub const M1_TARGET: &[EncounterId] = &[
    EncounterId::Cultist,
    EncounterId::JawWorm,
    EncounterId::Cultists3,
    EncounterId::JawWormHorde,
    EncounterId::Louse2,
    EncounterId::Louse3,
    EncounterId::SmallSlimes,
    EncounterId::LotsOfSlimes,
    EncounterId::BlueSlaver,
    EncounterId::RedSlaver,
    EncounterId::FungiBeasts2,
    EncounterId::TheMushroomLair,
    EncounterId::ColosseumSlavers,
    EncounterId::ExordiumWildlife,
];

/// The cards of M1's decks: the Ironclad starter cards and Slimed.
pub const M1_CARDS: &[CardId] = &[
    CardId::StrikeR,
    CardId::DefendR,
    CardId::Bash,
    CardId::Slimed,
];

/// The relics of M1's specs: Burning Blood, and Clockwork Souvenir (the only M1 source of
/// Artifact, Decision 3).
pub const M1_RELICS: &[RelicId] = &[RelicId::BurningBlood, RelicId::ClockworkSouvenir];

/// The nine monster classes M1 adds (plan §0). Coverage set `m1` requires each one's moves and
/// getMove leaves (`coverage::must_hit`).
pub const M1_NEW_MONSTERS: [MonsterId; 9] = [
    MonsterId::FuzzyLouseNormal,
    MonsterId::FuzzyLouseDefensive,
    MonsterId::AcidSlimeS,
    MonsterId::AcidSlimeM,
    MonsterId::SpikeSlimeS,
    MonsterId::SpikeSlimeM,
    MonsterId::FungiBeast,
    MonsterId::SlaverBlue,
    MonsterId::SlaverRed,
];

/// The encounters of `list` the engine implements (`monster_helper::is_implemented`), in
/// `list`'s order.
pub fn implemented_encounters(list: &[EncounterId]) -> Vec<EncounterId> {
    list.iter()
        .copied()
        .filter(|&e| monster_helper::is_implemented(e))
        .collect()
}

// Quarantine = exclude a class from gate presets and fix forward (notes/design.md "Verification
// pipeline"). A class listed here stays implemented (a spec, `@m1` or a plain id may still name
// it); only `@implemented`, and so the merge gate's and verify-all's broad campaigns, leave it
// out until its fix lands and the line goes. It works per card, relic, potion and encounter key,
// so anything else is quarantined through everything that reaches it:
// - a monster: every encounter key that builds it;
// - a power or a status card: the cards, relics and potions that apply or add it AND the encounters
//   whose monsters do (monsters apply Weak, Vulnerable, Frail, Entangle and Spore Cloud, and add
//   Slimed).
// Two things stay outside it: an explicit id after the preset (`@implemented,Infernal Blade`)
// adds a quarantined class back, and cards generated in combat (T2's card generation) come from
// the game's own pools. Adding a line edits this core file, so the change is reviewed (profile
// N).
//
// The random generators (Infernal Blade, Dead Branch, Enchiridion; T2) were quarantined until
// every card they can draw was ported, because under Exact content an unported pick ends the
// episode (`abstract_dungeon::return_truly_random_card_in_combat`); the red pool is complete
// since W3C (M2), and their lines went together with verify-all's `MASKED_ONLY_*`. Nilry's Codex
// and the Attack, Skill and Power potions (W3A, the CARD_CHOICE generators) followed once R-FX
// completed pending DEFERRED effects before the turn-start draw (under Corruption the boundary
// release had reset a Codex skill the draw made free; `tests/fixtures/w3a/`). The lists are
// empty.

/// Card classes kept out of `@implemented` (quarantine, above).
pub const QUARANTINE_CARDS: &[CardId] = &[];

/// Relic classes kept out of `@implemented` (quarantine, above).
pub const QUARANTINE_RELICS: &[RelicId] = &[];

/// Encounter keys kept out of `@implemented` (quarantine, above).
pub const QUARANTINE_ENCOUNTERS: &[EncounterId] = &[];

/// Potion classes kept out of `@implemented` (quarantine, above).
pub const QUARANTINE_POTIONS: &[PotionId] = &[];

/// Card classes outside the project's scope, kept out of `@implemented` for good (not a
/// quarantine: nothing is being fixed). The class stays ported and its id stays in the frozen
/// interface vocabulary (`python/sts_env/tests/golden/vocab_v1.*.json`), so a spec or an explicit
/// id may still name it; only the generated loadouts stop dealing it.
/// - **Pride:** only endless runs deal it, through the Grotesque Trophy blight
///   (J:blights/GrotesqueTrophy.java:27,42); the game's own curse draws leave it out
///   (`CardLibrary.getCurse`, J:helpers/CardLibrary.java:1028-1036, 1043-1051; the curse pool,
///   J:dungeons/AbstractDungeon.java:1286), and this project trains on normal runs (the user,
///   2026-10-01). It also copied itself onto the draw pile every turn of a stalled stress combat
///   (J:cards/curses/Pride.java:35-37): a 6,910-card discard pile at the step cap. From here on
///   no campaign, fixture or alloc test exercises Pride's port: only a spec or a config naming it
///   does (the env's possible-worlds test, `sts-env` `tests/it/sts_know.rs`, deals it by id).
pub const OUT_OF_SCOPE_CARDS: &[CardId] = &[CardId::Pride];

/// Potion classes that are `PORTED` except for the body of their `use`, a documented no-op
/// until the content it needs is ported (docs/DEVIATIONS.md §7). Such a potion is obtained, held,
/// discarded and drunk through the generic path exactly as in the jar; drinking it does nothing
/// more. Kept out of `@implemented` for good while listed (not a quarantine: nothing is being
/// fixed), and so out of the env's random potions (`sts_env::sts::potion_pool`); the lockstep
/// driver never drinks one (`sts-oracle`'s `Engine::departs`: the jar would run the real body),
/// and a replayed input that drinks one stops its combat as a `departure`. A spec, a config or
/// an explicit id may still name it, and Entropic Brew still draws it.
///
/// Empty since M3 track X (2026-10-04): the Colorless Potion, its one entry from 2026-10-01,
/// drinks for real now that the colorless cards are ported.
pub const NOOP_USE_POTIONS: &[PotionId] = &[];

/// The most `max_hp` a generated loadout draws (the user, 2026-10-01; notes/design.md "Generated
/// loadouts stay near real runs"): sts-diff's stress and edge loadouts and the determinism set's
/// stress loadout. Already past a normal run, which would take feeding all game. Their large-HP
/// buckets drew up to 999,999, and a player who could not die in 1000 turns met one who could
/// not win (0 energy, a hand size of 0, a harmless deck, Lagavulin's debuff): the combat ran to
/// the step cap, about two thirds of a campaign's compared decisions. A spec may still hold more
/// (`spec::MAX_HP_SUPPORTED`): the bounds are the generators', not `CombatSpec`'s, so fixtures
/// and repro files keep working. Only a `survival` episode (M5, test-only; sts-diff
/// `--survival`) waives it: its player has `game::SURVIVAL_HP` whatever the loadout drew
/// (the user, 2026-10-05, notes/design.md "M5 verification route").
pub const LOADOUT_MAX_HP: i32 = 300;

/// The least `energy_master` a generated loadout draws (the user, 2026-10-01): a player with 1
/// energy and a hand of expensive cards still reaches the "cannot play" paths. sts-diff's edge
/// loadouts keep their large values (up to `i32::MAX`, the overflow cases).
pub const LOADOUT_MIN_ENERGY: i32 = 1;

/// The least `master_hand_size` a generated loadout draws (the user, 2026-10-01; first decided
/// as 2). sts-diff's edge loadouts keep their large values (up to `i32::MAX`). A hand size of 0
/// (the turn draw's `amount <= 0` exit) is pinned by the jar fixture
/// `tests/fixtures/scope/draw_zero_hand_size.json`.
pub const LOADOUT_MIN_HAND_SIZE: i32 = 1;

/// `@implemented`'s cards: every card class the engine implements now
/// (`abstract_card::is_implemented`) outside [`QUARANTINE_CARDS`] and [`OUT_OF_SCOPE_CARDS`], and
/// in the jar's `CardLibrary` (`hash_order::CARD_LIBRARY`: 370 of the 372 ids, the curses
/// included), in `CardId` order. The two ids outside the library are the Watcher's option cards
/// Calm and Wrath, which only Wish's and the Stance Potion's choices make (`new ChooseCalm()` and
/// the like build them, J:cards/purple/Wish.java, J:potions/StancePotion.java): the oracle answers
/// `bad_request unknown card id` to a spec that names one, so a generated deck must not (the
/// wave's line found 120 spec disagreements in a 1000-combat Watcher campaign). An explicit id
/// still names any card.
pub fn implemented_cards() -> Vec<CardId> {
    use crate::generated::pools::hash_order::CARD_LIBRARY;
    CardId::ALL
        .into_iter()
        .filter(|c| {
            abstract_card::is_implemented(*c)
                && !QUARANTINE_CARDS.contains(c)
                && !OUT_OF_SCOPE_CARDS.contains(c)
                && CARD_LIBRARY.contains(c)
        })
        .collect()
}

/// `@implemented`'s relics: every relic class the engine implements now
/// (`relics::is_implemented`) outside [`QUARANTINE_RELICS`], less Red Circlet (a key the boss
/// pool's draw returns when it runs dry, never an object: `RelicLibrary.getRelic` makes a Circlet
/// of it, and a spec cannot name it on either side), in `RelicId` order.
pub fn implemented_relics() -> Vec<RelicId> {
    RelicId::ALL
        .into_iter()
        .filter(|r| {
            relics::is_implemented(*r)
                && !QUARANTINE_RELICS.contains(r)
                && *r != RelicId::RedCirclet
        })
        .collect()
}

/// `@implemented`'s cards for a character (`sts-diff --character`; the multi-character port's
/// step S4, D13): [`implemented_cards`] within the class's own colour (`getCardColor()`: red,
/// green, blue, purple), the colorless cards (the status cards and the cards made in combat
/// among them) and the curses. So a campaign of one class deals no other class's cards: a Defect
/// card in an Ironclad's deck channels into no orb slot on both sides and passes without testing
/// anything (docs/research/2026-11-22-multichar/scope/risks.md R6). An explicit id still deals
/// any card to anyone. For the Ironclad this is [`implemented_cards`] while no other class's
/// card is ported, and stays the red, colorless and curse cards afterwards. A colorless card
/// that only one other class's content makes ([`CLASS_COLORLESS`]: Shiv, the Watcher's) is dealt
/// to that class alone.
pub fn implemented_cards_for(class: PlayerClass) -> Vec<CardId> {
    let own = class.def().card_color;
    implemented_cards()
        .into_iter()
        .filter(|&c| {
            let color = c.def().color;
            (color == own || matches!(color, CardColor::Colorless | CardColor::Curse))
                && !CLASS_COLORLESS.iter().any(|&(k, cl)| k == c && cl != class)
        })
        .collect()
}

/// The colorless cards (SPECIAL rarity, or the Watcher's option cards) that only one other
/// class's content makes, with that class: the Silent's Shiv, and the Watcher's Miracle, Insight,
/// Smite, Safety, Through Violence, Expunger, Beta, Omega and five option cards (every colorless
/// card id past the Ironclad's, the census). No colour tells them apart; [`implemented_cards_for`]
/// keeps each out of the other classes' campaigns once it is ported (S10's shared leaf unit
/// ports Shiv and three option cards), as the env keeps them out of an Ironclad's config
/// (`sts_env::sts::ironclad_card`).
pub const CLASS_COLORLESS: &[(CardId, PlayerClass)] = &[
    (CardId::Shiv, PlayerClass::TheSilent),
    (CardId::Miracle, PlayerClass::Watcher),
    (CardId::Insight, PlayerClass::Watcher),
    (CardId::Smite, PlayerClass::Watcher),
    (CardId::Safety, PlayerClass::Watcher),
    (CardId::ThroughViolence, PlayerClass::Watcher),
    (CardId::Expunger, PlayerClass::Watcher),
    (CardId::Beta, PlayerClass::Watcher),
    (CardId::Omega, PlayerClass::Watcher),
    (CardId::BecomeAlmighty, PlayerClass::Watcher),
    (CardId::FameAndFortune, PlayerClass::Watcher),
    (CardId::LiveForever, PlayerClass::Watcher),
    (CardId::Calm, PlayerClass::Watcher),
    (CardId::Wrath, PlayerClass::Watcher),
];

/// `@implemented`'s relics for a character: [`implemented_relics`] within the libraries a run of
/// the class reads (`dungeons::run_relic`: the shared map, the class's own and the relics of no
/// map, Circlet), so another class's starter and class relics stay out. For the Ironclad this is
/// [`implemented_relics`] while no other class's relic is ported.
pub fn implemented_relics_for(class: PlayerClass) -> Vec<RelicId> {
    implemented_relics()
        .into_iter()
        .filter(|&r| crate::dungeons::run_relic(class, r))
        .collect()
}

/// `@implemented`'s potions for a character: [`implemented_potions`] within the class's potion
/// pool (`PotionHelper.getPotions(class, false)`: its three potions and the 30 shared ones), in
/// `PotionId` order. For the Ironclad this is [`implemented_potions`] while no other class's
/// potion is ported.
pub fn implemented_potions_for(class: PlayerClass) -> Vec<PotionId> {
    let pool = class.pools().potion_pool;
    implemented_potions()
        .into_iter()
        .filter(|p| pool.contains(p))
        .collect()
}

/// `@implemented`'s encounters: every encounter key the engine implements now
/// (`monster_helper::is_implemented`) outside [`QUARANTINE_ENCOUNTERS`], in `EncounterId` order.
pub fn all_implemented_encounters() -> Vec<EncounterId> {
    EncounterId::ALL
        .into_iter()
        .filter(|e| monster_helper::is_implemented(*e) && !QUARANTINE_ENCOUNTERS.contains(e))
        .collect()
}

/// `@implemented`'s potions: every potion class the engine implements now
/// (`potions::is_implemented`) outside [`QUARANTINE_POTIONS`] and [`NOOP_USE_POTIONS`], in
/// `PotionId` order.
pub fn implemented_potions() -> Vec<PotionId> {
    PotionId::ALL
        .into_iter()
        .filter(|p| {
            potions::is_implemented(*p)
                && !QUARANTINE_POTIONS.contains(p)
                && !NOOP_USE_POTIONS.contains(p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distinct<T: Ord + Copy>(xs: &[T]) -> bool {
        let mut v = xs.to_vec();
        v.sort_unstable();
        v.windows(2).all(|w| w[0] != w[1])
    }

    /// FNV-1a over the ids' discriminants, in order.
    fn ids_hash(ids: &[CardId]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for &c in ids {
            for b in (c as u16).to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        h
    }

    /// `@implemented` deals only cards of the jar's `CardLibrary` (the option cards Calm and
    /// Wrath, which Wish and the Stance Potion make, are not in it, and the oracle refuses a spec
    /// that names them); the Ironclad's list is the one it was before the rule (pinned).
    #[test]
    fn implemented_cards_are_library_cards() {
        use crate::generated::pools::hash_order::CARD_LIBRARY;
        let missing: Vec<CardId> = CardId::ALL
            .into_iter()
            .filter(|c| !CARD_LIBRARY.contains(c))
            .collect();
        assert_eq!(missing, [CardId::Calm, CardId::Wrath]);
        let ic = implemented_cards_for(PlayerClass::Ironclad);
        for class in [
            PlayerClass::Ironclad,
            PlayerClass::TheSilent,
            PlayerClass::Defect,
            PlayerClass::Watcher,
        ] {
            assert!(
                implemented_cards_for(class)
                    .iter()
                    .all(|c| CARD_LIBRARY.contains(c)),
                "{class:?}"
            );
        }
        assert_eq!((ic.len(), ids_hash(&ic)), (IC_LEN, IC_HASH));
        let w = implemented_cards_for(PlayerClass::Watcher);
        assert!(!w.contains(&CardId::Calm) && !w.contains(&CardId::Wrath));
        // An explicit id still names any card: the rule is `@implemented`'s alone.
        assert!(CardId::from_java_id("Calm").is_some());
    }

    /// The Ironclad's `@implemented` cards at 783018c6, before the library rule.
    const IC_LEN: usize = 132;
    const IC_HASH: u64 = 0xc10013c0ad3c3e0d;

    #[test]
    fn lists_are_the_plans() {
        assert_eq!(M1_TARGET.len(), 14);
        assert!(distinct(M1_TARGET) && distinct(ACT1_WEAK) && distinct(M1_CARDS));
        assert!(distinct(M1_RELICS) && distinct(&M1_NEW_MONSTERS));
        assert!(ACT1_WEAK.iter().all(|e| M1_TARGET.contains(e)));
        let names: Vec<&str> = ACT1_WEAK.iter().map(|e| e.java_id()).collect();
        assert_eq!(names, ["Cultist", "Jaw Worm", "2 Louse", "Small Slimes"]);
        let cards: Vec<&str> = M1_CARDS.iter().map(|c| c.java_id()).collect();
        assert_eq!(cards, ["Strike_R", "Defend_R", "Bash", "Slimed"]);
        let relics: Vec<&str> = M1_RELICS.iter().map(|r| r.java_id()).collect();
        assert_eq!(relics, ["Burning Blood", "ClockworkSouvenir"]);
    }

    #[test]
    fn implemented_encounters_filters_in_order() {
        let got = implemented_encounters(M1_TARGET);
        let want: Vec<EncounterId> = M1_TARGET
            .iter()
            .copied()
            .filter(|&e| monster_helper::is_implemented(e))
            .collect();
        assert_eq!(got, want);
        // M0's four are implemented and come first.
        assert_eq!(
            got[..4],
            [
                EncounterId::Cultist,
                EncounterId::JawWorm,
                EncounterId::Cultists3,
                EncounterId::JawWormHorde
            ]
        );
        let rev: Vec<EncounterId> = M1_TARGET.iter().rev().copied().collect();
        let mut back = implemented_encounters(&rev);
        back.reverse();
        assert_eq!(back, got);
    }

    /// `@implemented` is what the engine implements, less the quarantine and the out-of-scope
    /// cards, in id order; it holds M1's content (every M1 class is ported).
    #[test]
    fn implemented_is_every_ported_class_less_the_quarantine() {
        let cards = implemented_cards();
        let want: Vec<CardId> = CardId::ALL
            .into_iter()
            .filter(|&c| abstract_card::is_implemented(c))
            .filter(|c| !QUARANTINE_CARDS.contains(c) && !OUT_OF_SCOPE_CARDS.contains(c))
            .filter(|c| crate::generated::pools::hash_order::CARD_LIBRARY.contains(c))
            .collect();
        assert_eq!(cards, want);
        // Pride stays ported (a spec may name it); `@implemented` never deals it.
        assert!(abstract_card::is_implemented(CardId::Pride));
        assert!(!cards.contains(&CardId::Pride));
        assert!(distinct(OUT_OF_SCOPE_CARDS));
        assert!(
            OUT_OF_SCOPE_CARDS
                .iter()
                .all(|c| !QUARANTINE_CARDS.contains(c) && !M1_CARDS.contains(c))
        );
        let relic_list = implemented_relics();
        let want: Vec<RelicId> = RelicId::ALL
            .into_iter()
            .filter(|&r| relics::is_implemented(r))
            .filter(|r| !QUARANTINE_RELICS.contains(r))
            .filter(|r| *r != RelicId::RedCirclet)
            .collect();
        assert_eq!(relic_list, want);
        let encounters = all_implemented_encounters();
        let want: Vec<EncounterId> = EncounterId::ALL
            .into_iter()
            .filter(|&e| monster_helper::is_implemented(e))
            .filter(|e| !QUARANTINE_ENCOUNTERS.contains(e))
            .collect();
        assert_eq!(encounters, want);
        let quarantined = |c: &CardId| QUARANTINE_CARDS.contains(c);
        assert!(M1_CARDS.iter().all(|c| cards.contains(c) || quarantined(c)));
        let quarantined = |r: &RelicId| QUARANTINE_RELICS.contains(r);
        assert!(
            M1_RELICS
                .iter()
                .all(|r| relic_list.contains(r) || quarantined(r))
        );
        let quarantined = |e: &EncounterId| QUARANTINE_ENCOUNTERS.contains(e);
        assert!(
            M1_TARGET
                .iter()
                .all(|e| encounters.contains(e) || quarantined(e))
        );
        assert!(distinct(QUARANTINE_CARDS) && distinct(QUARANTINE_RELICS));
        assert!(distinct(QUARANTINE_ENCOUNTERS));
    }

    /// `@implemented`'s potions are the ported classes less the quarantine and the no-op uses,
    /// in id order.
    #[test]
    fn implemented_potions_are_the_ported_classes() {
        let want: Vec<PotionId> = PotionId::ALL
            .into_iter()
            .filter(|&p| {
                potions::is_implemented(p)
                    && !QUARANTINE_POTIONS.contains(&p)
                    && !NOOP_USE_POTIONS.contains(&p)
            })
            .collect();
        assert_eq!(implemented_potions(), want);
        assert!(distinct(QUARANTINE_POTIONS) && distinct(NOOP_USE_POTIONS));
    }

    /// `@implemented` per character: the Ironclad's lists are the unfiltered ones less the other
    /// classes' cards and relics (since the pilot, S8, the Silent's starter classes are ported
    /// and in the unfiltered lists; the Ironclad's campaigns' specs do not move), every list
    /// holds only what a run of the class can hold, and the shared content is in each.
    #[test]
    fn implemented_for_a_class_is_its_colour_and_pools() {
        // The Ironclad's `@implemented` cards, counted at the multi-character port's S10.
        const IRONCLAD_IMPLEMENTED_CARDS: usize = 132;
        use crate::generated::relics::RelicLibrary;
        use PlayerClass::{Defect, Ironclad, TheSilent, Watcher};
        let others = |color: CardColor| {
            matches!(
                color,
                CardColor::Green | CardColor::Blue | CardColor::Purple
            )
        };
        // Another class's colour, or a colorless card of another class (`CLASS_COLORLESS`).
        let unfiltered: Vec<CardId> = implemented_cards()
            .into_iter()
            .filter(|c| !others(c.def().color))
            .filter(|c| {
                !CLASS_COLORLESS
                    .iter()
                    .any(|&(k, cl)| k == *c && cl != Ironclad)
            })
            .collect();
        assert_eq!(implemented_cards_for(Ironclad), unfiltered);
        // Pinned apart from `CLASS_COLORLESS` too: the Ironclad's list is the implemented cards
        // among the ids before the port's (the env's `PRE_PORT_CARD_IDS`, 133: red, colorless
        // and curses), whatever the table says.
        let pre_port: Vec<CardId> = implemented_cards()
            .into_iter()
            .filter(|c| c.index() < 133 && !others(c.def().color))
            .collect();
        assert_eq!(implemented_cards_for(Ironclad), pre_port);
        assert_eq!(
            implemented_cards_for(Ironclad).len(),
            IRONCLAD_IMPLEMENTED_CARDS
        );
        for &(c, cl) in CLASS_COLORLESS {
            assert_eq!(c.def().color, CardColor::Colorless, "{c:?}");
            assert_ne!(cl, Ironclad, "{c:?}");
            assert!(!implemented_cards_for(Ironclad).contains(&c), "{c:?}");
        }
        let other_library = |r: &RelicId| {
            matches!(
                r.def().library,
                RelicLibrary::Green | RelicLibrary::Blue | RelicLibrary::Purple
            )
        };
        let unfiltered: Vec<RelicId> = implemented_relics()
            .into_iter()
            .filter(|r| !other_library(r))
            .collect();
        assert_eq!(implemented_relics_for(Ironclad), unfiltered);
        // Since wave unit S-r10-11 the Silent's three potions are ported and in the unfiltered
        // list; the Ironclad's is that list less the other classes' potions.
        let unfiltered: Vec<PotionId> = implemented_potions()
            .into_iter()
            .filter(|p| Ironclad.pools().potion_pool.contains(p))
            .collect();
        assert_eq!(implemented_potions_for(Ironclad), unfiltered);
        for p in [
            PotionId::PoisonPotion,
            PotionId::CunningPotion,
            PotionId::GhostInAJar,
        ] {
            assert!(implemented_potions().contains(&p), "{p:?}");
            assert!(implemented_potions_for(TheSilent).contains(&p), "{p:?}");
            assert!(!implemented_potions_for(Ironclad).contains(&p), "{p:?}");
        }
        // The pilot's classes are the Silent's, never the Ironclad's.
        let pilot = [
            CardId::StrikeG,
            CardId::DefendG,
            CardId::Neutralize,
            CardId::Survivor,
        ];
        for c in pilot {
            assert!(implemented_cards().contains(&c), "{c:?}");
            assert!(implemented_cards_for(TheSilent).contains(&c), "{c:?}");
            assert!(!implemented_cards_for(Ironclad).contains(&c), "{c:?}");
        }
        assert!(implemented_relics_for(TheSilent).contains(&RelicId::RingOfTheSnake));
        assert!(!implemented_relics_for(Ironclad).contains(&RelicId::RingOfTheSnake));
        for class in [Ironclad, TheSilent, Defect, Watcher] {
            let own = class.def().card_color;
            let cards = implemented_cards_for(class);
            assert!(cards.iter().all(|c| {
                let color = c.def().color;
                color == own || matches!(color, CardColor::Colorless | CardColor::Curse)
            }));
            // The colorless cards, the status cards and the curses are every class's.
            for c in [CardId::Finesse, CardId::Slimed, CardId::Regret] {
                assert!(cards.contains(&c), "{class:?} {c:?}");
            }
            let relics = implemented_relics_for(class);
            assert!(relics.contains(&RelicId::Anchor) && relics.contains(&RelicId::Circlet));
            let potions = implemented_potions_for(class);
            assert!(potions.contains(&PotionId::FirePotion));
            assert!(
                potions
                    .iter()
                    .all(|p| class.pools().potion_pool.contains(p))
            );
            if class != Ironclad {
                // Another class's campaign holds no red card, no red relic and no Ironclad potion.
                assert!(!cards.contains(&CardId::Bash), "{class:?}");
                assert!(!relics.contains(&RelicId::BurningBlood), "{class:?}");
                assert!(!relics.contains(&RelicId::BlackBlood), "{class:?}");
                assert!(!potions.contains(&PotionId::BloodPotion), "{class:?}");
            }
        }
    }

    /// A no-op use is a departure of a ported class: each listed class is `PORTED` (the engine
    /// holds it under Exact content) and stays out of `@implemented`.
    #[test]
    fn noop_use_potions_are_ported_and_not_dealt() {
        let dealt = implemented_potions();
        for &p in NOOP_USE_POTIONS {
            assert!(potions::is_implemented(p), "{p:?}");
            assert!(!dealt.contains(&p), "{p:?}");
        }
    }
}
