//! Belief over construction-time attack dice (`FuzzyLouseNormal`, `FuzzyLouseDefensive`,
//! `Darkling`).
//!
//! Constraints come from the displayed attack intent damage and public combat modifiers at
//! agent decisions. Unobserved dice remain uniformly distributed over their construction range.

use crate::Game;
use crate::cards::damage_info::{self, DamageInfo};
use crate::characters::abstract_player::has_relic;
use crate::creature::Creature;
use crate::generated::enums::{Intent, RoomPhase};
use crate::generated::ids::{MonsterId, RelicId};
use crate::monsters::{Monster, MonsterAi, abstract_monster};

use super::Gen;

fn range(monster: &Monster, ascension: i32) -> Option<(usize, i32, u8)> {
    let high_ascension = ascension >= 2;
    match monster.id {
        MonsterId::FuzzyLouseNormal | MonsterId::FuzzyLouseDefensive => {
            Some((0, if high_ascension { 6 } else { 5 }, 3))
        }
        MonsterId::Darkling => Some((1, if high_ascension { 9 } else { 7 }, 5)),
        _ => None,
    }
}

fn displayed_die_attack(monster: &Monster) -> bool {
    // Both dice back the only single-hit attack of their respective monsters.
    !monster.c.is_dying
        && !monster.c.is_dead
        && !monster.c.is_escaping
        && monster.intent == Intent::Attack
        && !monster.is_multi_dmg
}

/// Narrow each monster's compatible spawn-damage bitmask from the currently displayed intent.
pub fn note_public_intents(g: &mut Game) {
    if g.room.phase != RoomPhase::Combat
        || g.player.c.is_dead
        || has_relic(g, RelicId::RunicDome)
    {
        return;
    }
    for index in 0..g.mons.list.len() {
        let monster = &g.mons.list[index];
        let Some((_, lo, count)) = range(monster, g.ascension_level) else {
            continue;
        };
        if !displayed_die_attack(monster) {
            continue;
        }

        let mut compatible = 0;
        for offset in 0..count {
            let attack = abstract_monster::intent_damage(g, monster.r, lo + i32::from(offset));
            if attack == monster.intent_dmg {
                compatible |= 1_u8 << offset;
            }
        }
        if compatible != 0 {
            g.mons.list[index].know.visible_damage_rolls &= compatible;
        }
    }
}

pub(super) fn redraw(g: &mut Game, seed: u64) {
    if g.room.phase != RoomPhase::Combat {
        return;
    }
    let mut rng = Gen(seed ^ 0x696e_7465_6e74_6870);
    for index in 0..g.mons.list.len() {
        let monster = &g.mons.list[index];
        let Some((damage_slot, lo, count)) = range(monster, g.ascension_level) else {
            continue;
        };
        let full_mask = (1_u8 << count) - 1;
        let masked = monster.know.visible_damage_rolls & full_mask;
        let candidates = if masked != 0 { masked } else { full_mask };
        let rank = rng.below(u64::from(candidates.count_ones())) as usize;
        let offset = (0..count)
            .filter(|&i| candidates & (1 << i) != 0)
            .nth(rank)
            .expect("a sampled candidate rank is valid");
        let base = lo + i32::from(offset);
        let r = monster.r;
        let creature = Creature::Monster(r);
        let mut damage = DamageInfo::normal(Some(creature), base);
        damage_info::apply_powers(g, &mut damage, creature, Creature::Player);
        if abstract_monster::apply_back_attack(g, r) {
            damage.output = (damage.output as f32 * 1.5) as i32;
        }
        let current_attack = displayed_die_attack(monster);
        let monster = &mut g.mons.list[index];
        match &mut monster.ai {
            MonsterAi::FuzzyLouseNormal(fields) => fields.bite_damage = base,
            MonsterAi::FuzzyLouseDefensive(fields) => fields.bite_damage = base,
            MonsterAi::Darkling(fields) => fields.nip_dmg = base,
            _ => unreachable!("only the identified monsters have a construction-time damage die"),
        }
        monster.damage[damage_slot] = damage;
        if current_attack && let Some(mv) = monster.move_.as_mut() {
            mv.base_damage = base;
            monster.intent_base_dmg = base;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::determinize;
    use crate::generated::enums::Intent;
    use crate::monsters::beyond::darkling;
    use crate::monsters::exordium::louse_normal;

    #[test]
    fn unrevealed_louse_bite_damage_is_resampled_independently_of_true_roll() {
        let mut a = Game::new_run(42, 20, None);
        a.room.phase = RoomPhase::Combat;
        let r = louse_normal::new(&mut a, 0.0, 0.0);
        abstract_monster::set_move_named(&mut a, r, 4, Intent::Buff);
        abstract_monster::create_intent(&mut a, r);

        let mut b = a.clone();
        if let MonsterAi::FuzzyLouseNormal(f) = &mut a.mons.get_mut(r).ai {
            f.bite_damage = 6;
        }
        if let MonsterAi::FuzzyLouseNormal(f) = &mut b.mons.get_mut(r).ai {
            f.bite_damage = 8;
        }
        note_public_intents(&mut a);
        note_public_intents(&mut b);

        let mut seen = BTreeSet::new();
        for seed in 1_u64..=32 {
            let mut sa = a.clone();
            let mut sb = b.clone();
            determinize::determinize(&mut sa, seed);
            determinize::determinize(&mut sb, seed);
            let da = match &sa.mons.get(r).ai {
                MonsterAi::FuzzyLouseNormal(f) => f.bite_damage,
                _ => unreachable!(),
            };
            let db = match &sb.mons.get(r).ai {
                MonsterAi::FuzzyLouseNormal(f) => f.bite_damage,
                _ => unreachable!(),
            };
            assert_eq!(da, db, "seed {seed}");
            seen.insert(da);
        }
        assert_eq!(seen, BTreeSet::from([6, 7, 8]));
    }

    #[test]
    fn displayed_darkling_nip_damage_is_preserved_across_determinization() {
        let mut g = Game::new_run(42, 20, None);
        g.room.phase = RoomPhase::Combat;
        let r = darkling::new(&mut g, 0.0, 0.0);
        if let MonsterAi::Darkling(f) = &mut g.mons.get_mut(r).ai {
            f.nip_dmg = 11;
        }
        abstract_monster::set_move_dmg(&mut g, r, 3, Intent::Attack, 11);
        abstract_monster::create_intent(&mut g, r);
        note_public_intents(&mut g);

        for seed in 1_u64..=16 {
            let mut s = g.clone();
            determinize::determinize(&mut s, seed);
            let nip = match &s.mons.get(r).ai {
                MonsterAi::Darkling(f) => f.nip_dmg,
                _ => unreachable!(),
            };
            assert_eq!(nip, 11);
            assert_eq!(s.mons.get(r).intent_base_dmg, 11);
        }
    }
}
