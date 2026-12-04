//! Static per-id tables (`env.static_tables()`, DESIGN §7.4) and vocabulary names for the real
//! game, from the jar dumps in `sts_engine::generated`. Rows are indexed like the id columns:
//! the `ids.lock` index plus one (row 0 = none).
//!
//! Columns without a jar dump are declared `reserved` in the schema (0.4, M1 plan Decision 10)
//! and stay zero: all of `power_meta` and `monster_meta`, `move_meta`'s intent and base damage,
//! and `potion_meta` column 2 (usable out of combat). `event_option_meta` and `neow_meta` stay
//! zero (no jar dump fills them; their shapes are frozen in v1.2).

use crate::game::StaticTables;
use crate::schema::{ENCOUNTER_MONSTER_SLOTS, cm, em, pm, rm, vm};
use sts_engine::generated::cards::flag;
use sts_engine::generated::enums::{NeowRewardDrawback, NeowRewardType};
use sts_engine::generated::ids::{
    CardId, EncounterId, EventId, MonsterId, OrbId, PotionId, PowerId, RelicId,
};
use sts_engine::generated::monsters::MOVES;
use sts_engine::rewards::chests::ChestKind;
use sts_engine::rewards::reward_item::RewardType;
use sts_engine::ui::campfire::CampfireOptionKind;

use super::view;

fn code(ordinal: usize) -> i16 {
    ordinal as i16 + 1
}

/// The static tables of the real game.
pub fn static_tables() -> StaticTables {
    let mut t = StaticTables::zeroed();
    for id in CardId::ALL {
        let d = id.def();
        let (b, u) = (&d.base, &d.upgraded);
        let r = id.index() + 1;
        let set = |t: &mut StaticTables, col: usize, v: i32| t.set("card_meta", r, col, v as i16);
        set(&mut t, cm::TYPE, code(d.card_type.index()) as i32);
        set(&mut t, cm::RARITY, code(d.rarity.index()) as i32);
        set(&mut t, cm::COLOR, code(d.color.index()) as i32);
        set(&mut t, cm::TARGET, code(b.target.index()) as i32);
        set(&mut t, cm::COST, b.cost);
        set(&mut t, cm::COST_UPG, u.cost);
        set(&mut t, cm::DAMAGE, b.base_damage);
        set(&mut t, cm::DAMAGE_UPG, u.base_damage - b.base_damage);
        set(&mut t, cm::BLOCK, b.base_block);
        set(&mut t, cm::BLOCK_UPG, u.base_block - b.base_block);
        set(&mut t, cm::MAGIC, b.base_magic_number);
        set(
            &mut t,
            cm::MAGIC_UPG,
            u.base_magic_number - b.base_magic_number,
        );
        set(&mut t, cm::ETHEREAL, b.has_flag(flag::ETHEREAL) as i32);
        set(&mut t, cm::EXHAUST, b.has_flag(flag::EXHAUST) as i32);
        set(&mut t, cm::INNATE, b.has_flag(flag::INNATE) as i32);
        set(
            &mut t,
            cm::RETAIN,
            (b.has_flag(flag::RETAIN) || b.has_flag(flag::SELF_RETAIN)) as i32,
        );
    }
    for id in RelicId::ALL {
        t.set(
            "relic_meta",
            id.index() + 1,
            rm::TIER,
            code(id.def().tier.index()),
        );
    }
    for id in PotionId::ALL {
        let d = id.def();
        let r = id.index() + 1;
        t.set("potion_meta", r, pm::RARITY, code(d.rarity.index()));
        t.set(
            "potion_meta",
            r,
            pm::TARGET_REQUIRED,
            d.target_required as i16,
        );
        t.set("potion_meta", r, pm::POTENCY, d.potency as i16);
    }
    for (i, m) in MOVES.iter().enumerate() {
        t.set("move_meta", i + 1, vm::MONSTER_ID, code(m.monster.index()));
        t.set("move_meta", i + 1, vm::MOVE_BYTE, m.byte as i16);
    }
    // Each encounter's expected monsters (schema 1.19, the spec's §2.2b): row `id + 1`, pair `k`
    // (`monster_id` in `code`'s coding, `count` × 100) at `(id + 1) * ENCOUNTER_MONSTER_SLOTS + k`.
    for id in EncounterId::ALL {
        let pairs = sts_engine::next_rooms::encounter_monster_counts(id);
        for (k, (monster, count)) in pairs.into_iter().enumerate() {
            let row = (id.index() + 1) * ENCOUNTER_MONSTER_SLOTS + k;
            t.set("encounter_meta", row, em::MONSTER_ID, monster);
            t.set("encounter_meta", row, em::COUNT, count);
        }
    }
    t
}

/// The name of every id of each vocabulary, index = id column value − 1 (Java string ids; a
/// move is `"<monster id>:<constant name>"`; since the v1.2 freeze also the meta vocabularies:
/// an event's id (`scalars.event_id`, an EVENT option's `content_id`), and the option code
/// tables by their code ([`by_code`] over `view`'s `*_code` functions): Neow's `NeowRewardType`
/// and `NeowRewardDrawback` constants (a NEOW option's `content_id` and `p0`), `RewardType` (a
/// REWARD option's `content_id`), the campfire option and chest classes (CAMPFIRE's and CHEST's);
/// since schema 2.0 the orbs (`orbs.orb_id`: Dark, Empty, Frost, Lightning, Plasma).
/// `event_label` has no names: a label index is a position in its event's own strings).
pub fn vocab_names() -> Vec<(&'static str, Vec<String>)> {
    vec![
        (
            "card",
            CardId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "relic",
            RelicId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "potion",
            PotionId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "power",
            PowerId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "monster",
            MonsterId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "encounter",
            EncounterId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "move",
            MOVES
                .iter()
                .map(|m| format!("{}:{}", m.monster.java_id(), m.name))
                .collect(),
        ),
        (
            "event",
            EventId::ALL
                .iter()
                .map(|x| x.java_id().to_string())
                .collect(),
        ),
        (
            "neow_type",
            by_code(&NeowRewardType::ALL, view::neow_type_code, |t| {
                t.java_name()
            }),
        ),
        (
            "neow_drawback",
            by_code(&NeowRewardDrawback::ALL, view::neow_drawback_code, |d| {
                d.java_name()
            }),
        ),
        (
            "reward_type",
            by_code(&REWARD_TYPES, view::reward_type_code, RewardType::java_name),
        ),
        (
            "campfire_option",
            by_code(&CAMPFIRE_OPTIONS, view::campfire_option_code, |k| {
                simple_name(k.java_class())
            }),
        ),
        (
            "chest_kind",
            by_code(&CHEST_KINDS, view::chest_code, |k| {
                simple_name(k.java_class())
            }),
        ),
        (
            "orb",
            OrbId::ALL.iter().map(|x| x.java_id().to_string()).collect(),
        ),
    ]
}

const REWARD_TYPES: [RewardType; 7] = [
    RewardType::Card,
    RewardType::Gold,
    RewardType::Relic,
    RewardType::Potion,
    RewardType::StolenGold,
    RewardType::EmeraldKey,
    RewardType::SapphireKey,
];
const CAMPFIRE_OPTIONS: [CampfireOptionKind; 6] = [
    CampfireOptionKind::Rest,
    CampfireOptionKind::Smith,
    CampfireOptionKind::Lift,
    CampfireOptionKind::Toke,
    CampfireOptionKind::Dig,
    CampfireOptionKind::Recall,
];
const CHEST_KINDS: [ChestKind; 4] = [
    ChestKind::Small,
    ChestKind::Medium,
    ChestKind::Large,
    ChestKind::Boss,
];

/// A Java class's simple name (`ui.campfire.RestOption` → `RestOption`).
fn simple_name(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

/// The names of a code table (an option's per-kind code, `view::*_code`), index = code − 1: built
/// from the code function, so the frozen vocabulary moves whenever the encoding does. Panics
/// unless the codes are exactly 1..=n.
fn by_code<T: Copy>(all: &[T], code: fn(T) -> i32, name: fn(T) -> &'static str) -> Vec<String> {
    let mut v: Vec<(i32, &str)> = all.iter().map(|&t| (code(t), name(t))).collect();
    v.sort_unstable();
    for (i, (c, n)) in v.iter().enumerate() {
        assert_eq!(*c, i as i32 + 1, "the code of {n}");
    }
    v.into_iter().map(|(_, n)| n.to_string()).collect()
}
