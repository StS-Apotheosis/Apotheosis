//! Java: (none) — the static table of the relics' `onEquip` effects on the master deck and the
//! max HP ([`crate::deck_effect`]; the RL env's `act_deck` table, schema 1.22), read from the
//! relics' own `on_equip` in this directory. A relic not named here changes neither when obtained
//! (energy, potion slots, counters, gold, a Bottled relic's mark and a reward screen's card items
//! are not the table's).

use crate::deck_effect::{Effect, Pick, can_upgrade, purgeable, upgradable, upgrade_some};
use crate::generated::enums::{CardTags, CardType};
use crate::generated::ids::{CardId, RelicId};

/// The atoms of `id`'s `onEquip` (after its ADD_RELIC atom).
pub fn equip(id: RelicId, e: &mut Effect<'_>) {
    let ctx = e.ctx();
    match id {
        // A Necronomicurse through a `ShowCardAndObtainEffect` (necronomicon.rs `on_equip`).
        RelicId::Necronomicon => e.obtain(CardId::Necronomicurse, 0),
        // A confirmation grid of Curse of the Bell, whose lone confirm obtains it through a
        // `FastCardObtainEffect`, then a reward screen of three random screenless relics
        // (calling_bell.rs `on_equip`, `update`).
        RelicId::CallingBell => {
            e.obtain(CardId::CurseOfTheBell, 0);
            e.random_offer();
        }
        // The max HP relics (mango.rs, pear.rs, strawberry.rs, waffle.rs: `increaseMaxHp`).
        RelicId::Mango => e.max_hp(14),
        RelicId::Pear => e.max_hp(10),
        RelicId::Strawberry => e.max_hp(7),
        RelicId::LeesWaffle => e.max_hp(7),
        // Up to three purgeable cards transformed and upgraded, at once or through a grid
        // (astrolabe.rs).
        RelicId::Astrolabe => {
            if ctx.candidates(purgeable).n > 0 {
                e.random();
            }
        }
        // Every starter Strike and Defend transformed (pandoras_box.rs).
        RelicId::PandorasBox => {
            if ctx.candidates(|d| is_starter(d.id)).n > 0 {
                e.random();
            }
        }
        // Two purgeable cards removed (empty_cage.rs): every one at once when at most two, else a
        // two-pick grid (no cancel): a plain DEFERRED, or the removals themselves when the
        // purgeable cards are all one card.
        RelicId::EmptyCage => {
            let c = ctx.candidates(purgeable);
            if c.n > 2 {
                e.open_grid(c, 2, false, Pick::Remove);
            } else {
                for d in ctx.deck {
                    if purgeable(d) {
                        e.remove(d.id, d.upgrades);
                    }
                }
            }
        }
        // A grid over the whole deck whose pick is duplicated (dollys_mirror.rs; no cancel).
        RelicId::DollysMirror => {
            let c = ctx.candidates(|_| true);
            if c.n > 0 {
                e.open_grid(c, 1, false, Pick::Duplicate);
            }
        }
        // Four card items on a reward screen (orrery.rs): random cards.
        RelicId::Orrery => e.random_offer(),
        // One random upgradable card upgraded (at once: RANDOM, or the card itself when the
        // candidates are one card), 5 max HP, then a reward screen of gold, a potion and a card
        // item of random cards (tiny_house.rs).
        RelicId::TinyHouse => {
            upgrade_some(e, 1, upgradable);
            e.max_hp(5);
            e.random_offer();
        }
        // Two random upgradable attacks (skills) upgraded (whetstone.rs, war_paint.rs).
        RelicId::Whetstone => upgrade_some(e, 2, |d| {
            can_upgrade(d.id, d.upgrades) && d.id.def().card_type == CardType::Attack
        }),
        RelicId::WarPaint => upgrade_some(e, 2, |d| {
            can_upgrade(d.id, d.upgrades) && d.id.def().card_type == CardType::Skill
        }),
        // Every other relic: no deck or max HP change. Black Blood replaces the starter in slot 0
        // at the boss relic screen (Burning Blood leaves: v1 has no atom for a relic given up).
        _ => {}
    }
}

/// A starter Strike or Defend (the class's tags, `CardTags.STARTER_STRIKE`/`STARTER_DEFEND`).
pub fn is_starter(c: CardId) -> bool {
    let base = &c.def().base;
    base.has_tag(CardTags::StarterStrike) || base.has_tag(CardTags::StarterDefend)
}
