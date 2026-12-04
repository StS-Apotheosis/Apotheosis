//! Java: com/megacrit/cardcrawl/monsters/MonsterInfo.java — the weighted entry of an act's
//! encounter pools (`generated::lists::Weighted`): `normalizeWeights` and `roll`.

use crate::generated::ids::EncounterId;
use crate::generated::lists::Weighted;
use crate::num::java_float_compare;

/// `normalizeWeights(list)` (:19-33): `Collections.sort(list)` (stable; `compareTo` is
/// `Float.compare` on the weights, :48-50), the f32 total summed in that order, then each weight
/// divided by it (`fdiv`). The `Settings.isInfo` logging is skipped.
pub fn normalize_weights(list: &mut [Weighted]) {
    list.sort_by(|a, b| java_float_compare(a.weight, b.weight));
    let mut total = 0.0f32;
    for i in list.iter() {
        total += i.weight;
    }
    for i in list.iter_mut() {
        i.weight /= total;
    }
}

/// `roll(list, roll)` (:35-46): the first entry whose running f32 total exceeds `roll`
/// (`fcmpg; ifge`: `roll < currentWeight`). Java returns the string `"ERROR"` when none does,
/// which the f32 running total of a normalised pool can allow by one ulp for a roll just below
/// 1; that is `None` here, and the caller stops the episode.
pub fn roll(list: &[Weighted], roll: f32) -> Option<EncounterId> {
    let mut current_weight = 0.0f32;
    for i in list {
        current_weight += i.weight;
        if roll < current_weight {
            return Some(i.encounter);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/MonsterInfo.java:19-46): the normalisation reproduces the jar's
    //! normalised pools bit for bit, and `roll` walks the running f32 total.

    use super::*;
    use crate::generated::lists::ACTS;

    /// Every act's every `generateX` call: `normalize_weights(raw) == pool` (the generated
    /// `pool` is the jar's list after `MonsterInfo.normalizeWeights`).
    #[test]
    fn normalisation_reproduces_the_generated_pools() {
        let mut calls = 0;
        for act in &ACTS {
            for call in act.monster_list_calls {
                let mut list: Vec<Weighted> = call.raw.to_vec();
                normalize_weights(&mut list);
                assert_eq!(list.len(), call.pool.len(), "{}", act.dungeon_id);
                for (got, want) in list.iter().zip(call.pool) {
                    assert_eq!(got.encounter, want.encounter, "{}", act.dungeon_id);
                    assert_eq!(
                        got.weight.to_bits(),
                        want.weight.to_bits(),
                        "{} {:?}",
                        act.dungeon_id,
                        got.encounter
                    );
                }
                calls += 1;
            }
        }
        assert_eq!(calls, 12);
    }

    /// `roll`: the first entry whose running total exceeds the roll; a roll past every total is
    /// Java's "ERROR" (`None`). Exordium's elites are three 0x3eaaaaab (0.33333334) weights: the
    /// running totals are 0.33333334, 0.6666667 and 1.0 (f32), so no roll in [0, 1) misses and
    /// the pick is by thirds.
    #[test]
    fn roll_walks_the_running_total() {
        let elites = ACTS[0].monster_list_calls[3].pool;
        let third = f32::from_bits(0x3eaa_aaab);
        assert_eq!(elites[0].weight, third);
        assert_eq!(roll(elites, 0.0), Some(elites[0].encounter));
        assert_eq!(
            roll(elites, f32::from_bits(0x3eaa_aaaa)),
            Some(elites[0].encounter)
        );
        assert_eq!(roll(elites, third), Some(elites[1].encounter));
        assert_eq!(roll(elites, 0.9999999), Some(elites[2].encounter));
        assert_eq!(roll(elites, 1.0), None);
        let short = [Weighted {
            encounter: elites[0].encounter,
            weight: 0.5,
        }];
        assert_eq!(roll(&short, 0.5), None);
        assert_eq!(roll(&short, 0.49999997), Some(elites[0].encounter));
    }
}
