//! Java: com/megacrit/cardcrawl/helpers/SeedHelper.java (`getString`) and
//! com/megacrit/cardcrawl/helpers/TrialHelper.java (`isTrialSeed`): trial-name seeds.
//!
//! `Embark` replaces a seed whose string is a trial key with a time-seeded one
//! (J:screens/charSelect/CharacterSelectScreen.java:310-316), so such a seed never starts the run
//! it names. The oracle refuses them (`refused_seed`, protocol.md §4.4-4.5) and so does
//! [`crate::spec::CombatSpec::validate`]; seed samplers must skip them (DESIGN §8).

/// `SeedHelper.CHARACTERS` (:8): base 35, no `O`.
const CHARACTERS: &[u8; 35] = b"0123456789ABCDEFGHIJKLMNPQRSTUVWXYZ";

/// `SEED_DEFAULT_LENGTH` (:10): `getString(Long.MIN_VALUE).length()`, also the longest string
/// (`u64::MAX` has 13 base-35 digits).
pub const SEED_MAX_LENGTH: usize = 13;

/// The keys of `TrialHelper.trialKeysMap` (J:helpers/TrialHelper.java:24-36) as
/// `formatKey` = `SeedHelper.sterilizeString` (J:helpers/SeedHelper.java:49-53) leaves them:
/// trimmed, upper-cased, `O` replaced by `0` (every key matches `([A-Z]*[0-9]*)*`).
pub const TRIAL_KEYS: [&str; 13] = [
    "RAND0MM0DS",   // RandomMods
    "DAILYM0DS",    // DailyMods
    "STARTERDECK",  // StarterDeck
    "INCEPTI0N",    // Inception
    "FADEAWAY",     // FadeAway
    "PRAISESNECK0", // PraiseSnecko
    "Y0URET00SL0W", // YoureTooSlow
    "MYTRUEF0RM",   // MyTrueForm
    "DRAFT",        // Draft
    "MEGADRAFT",    // MegaDraft
    "1HITW0NDER",   // 1HitWonder
    "M0RECARDS",    // MoreCards
    "CURSED",       // Cursed
];

/// `getString(seed)` (:55-69): the unsigned value of `seed` in base 35, most significant digit
/// first, no leading zeros (`""` for 0). Writes into `buf` and returns the used tail.
pub fn get_string(seed: i64, buf: &mut [u8; SEED_MAX_LENGTH]) -> &[u8] {
    // new BigInteger(Long.toUnsignedString(seed))
    let mut leftover = seed as u64;
    let mut start = SEED_MAX_LENGTH;
    while leftover != 0 {
        start -= 1;
        buf[start] = CHARACTERS[(leftover % 35) as usize];
        leftover /= 35;
    }
    &buf[start..]
}

/// `getLong(seedStr)` (:71-87): upper-case, `O` → `0`, then Horner in base 35 with Java `long`
/// wrapping. An invalid character counts as digit -1, as `indexOf` makes it in Java.
pub fn get_long(seed_str: &str) -> i64 {
    seed_str.chars().fold(0i64, |total, c| {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            c => c,
        };
        let remainder = CHARACTERS
            .iter()
            .position(|&x| char::from(x) == c)
            .map_or(-1, |i| i as i64);
        total.wrapping_mul(35).wrapping_add(remainder)
    })
}

/// The seeds that spell [`TRIAL_KEYS`], in that order (`getLong` of each key).
pub fn trial_seeds() -> [i64; 13] {
    TRIAL_KEYS.map(get_long)
}

/// `TrialHelper.isTrialSeed(SeedHelper.getString(seed))` (J:helpers/TrialHelper.java:44-47).
pub fn is_trial_seed(seed: i64) -> bool {
    let mut buf = [0u8; SEED_MAX_LENGTH];
    let s = get_string(seed, &mut buf);
    TRIAL_KEYS.iter().any(|k| k.as_bytes() == s)
}

/// The trial key `seed` spells, if any.
pub fn trial_name(seed: i64) -> Option<&'static str> {
    let mut buf = [0u8; SEED_MAX_LENGTH];
    let s = get_string(seed, &mut buf);
    TRIAL_KEYS.iter().copied().find(|k| k.as_bytes() == s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_of(seed: i64) -> String {
        let mut buf = [0u8; SEED_MAX_LENGTH];
        String::from_utf8(get_string(seed, &mut buf).to_vec()).unwrap()
    }

    #[test]
    fn get_string_is_unsigned_base_35() {
        assert_eq!(string_of(0), "");
        assert_eq!(string_of(34), "Z");
        assert_eq!(string_of(35), "10");
        // SEED_DEFAULT_LENGTH: Long.MIN_VALUE has 13 digits, and so does -1 (u64::MAX).
        assert_eq!(string_of(i64::MIN).len(), SEED_MAX_LENGTH);
        assert_eq!(string_of(-1).len(), SEED_MAX_LENGTH);
        for seed in [1i64, 7, 20635678, i64::MAX, 1 << 40, 123_456_789_012_345] {
            assert_eq!(get_long(&string_of(seed)), seed);
        }
    }

    /// DESIGN §5: 20635678 spells "DRAFT" (found on the jar by the T2 review); the oracle
    /// refuses every seed below with `refused_seed` (checked with sts-diff, lockstep round 2).
    #[test]
    fn trial_names_and_seeds() {
        assert_eq!(get_long("DRAFT"), 20635678);
        assert_eq!(get_long("draft"), 20635678);
        assert_eq!(get_long("RandomMods"), get_long("RAND0MM0DS"));
        assert_eq!(get_long("-"), -1);
        assert_eq!(trial_name(20635678), Some("DRAFT"));
        for k in TRIAL_KEYS {
            // No key starts with '0', so each names exactly one seed.
            assert_ne!(k.as_bytes()[0], b'0');
            let seed = get_long(k);
            assert!(seed > 0, "{k}");
            assert!(is_trial_seed(seed), "{k} = {seed}");
            assert_eq!(trial_name(seed), Some(k));
            assert!(!is_trial_seed(seed + 1) && !is_trial_seed(seed - 1));
        }
        assert_eq!(trial_seeds()[8], 20635678);
        for seed in [0i64, 1, -1, i64::MIN, i64::MAX, 12345] {
            assert!(!is_trial_seed(seed));
        }
    }
}
