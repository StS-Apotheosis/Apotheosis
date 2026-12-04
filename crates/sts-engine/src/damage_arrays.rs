//! Java: (none) — the per-monster `int[]` damage arrays: `AbstractCard.multiDamage`
//! (`new int[monsters.size()]` at every `applyPowers`/`calculateCardDamage` of the multi-damage
//! branch), the `damage` array DamageAllEnemiesAction, VampireDamageAllEnemiesAction and
//! WhirlwindAction hold, and `DamageInfo.createDamageMatrix`'s result. Each array lives in one
//! buffer per [`Game`](crate::Game) ([`DamageArrays`]) and is named by a [`MultiDamage`] handle,
//! so no array owns a heap allocation, whatever the number of monsters: a spawn tree (Slime
//! Boss's seven slimes) or an encounter that spawns again and again makes the arrays longer, not
//! the decision path allocate (DESIGN §11). The buffer is reserved once per game and grows by
//! amortised doubling; nothing is freed within an episode.
//!
//! **Sharing.** Java never writes one of these arrays in place after building it: the card's
//! `applyPowers`/`calculateCardDamage` assign a new array each time (J:cards/AbstractCard.java:
//! 2804, 2943), and the actions only read theirs. The engine reuses a card's own array in place
//! when the length is unchanged ([`DamageArrays::card_array`]), so a card's array is never shared:
//! a card's `use` that hands its `multiDamage` to an action passes a copy ([`DamageArrays::copy`]),
//! indistinguishable from Java's shared object, while actions share theirs by handle
//! (WhirlwindAction's hits all read the card's one array, as in Java).

/// A Java `int[]` of per-monster damage, in `room.monsters` order: a handle into
/// [`DamageArrays`]. Equality is the handle's (Java's `==`), never the elements'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiDamage {
    start: u32,
    len: u32,
}

impl MultiDamage {
    /// The array's `length`.
    pub fn len(self) -> usize {
        self.len as usize
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }
}

/// Every per-monster damage array of the episode, end to end (module docs). Not Java state: the
/// canonical dump and every reader see the arrays' elements through their handles.
#[derive(Debug, PartialEq, Eq)]
pub struct DamageArrays {
    data: Vec<i32>,
}

crate::clone_fields!(DamageArrays { data });

impl Default for DamageArrays {
    fn default() -> Self {
        Self::new()
    }
}

impl DamageArrays {
    /// The capacity reserved with the game: a combat's card arrays (one per card that took the
    /// multi-damage branch, a monster group long) and the arrays its multi-damage plays and
    /// relic, power and potion triggers build fit for a long while before the buffer first grows.
    pub const RESERVE: usize = 1024;

    pub fn new() -> DamageArrays {
        DamageArrays {
            data: Vec::with_capacity(Self::RESERVE),
        }
    }

    /// `new int[n]`: a new array of `n` zeros.
    pub fn alloc(&mut self, n: usize) -> MultiDamage {
        let start = self.data.len();
        self.data.resize(start + n, 0);
        MultiDamage {
            start: u32::try_from(start).expect("damage arrays past u32"),
            len: u32::try_from(n).expect("a damage array past u32"),
        }
    }

    /// A new array of `n` copies of `v`.
    pub fn filled(&mut self, v: i32, n: usize) -> MultiDamage {
        let h = self.alloc(n);
        self.get_mut(h).fill(v);
        h
    }

    /// A new array holding `v`.
    pub fn from_slice(&mut self, v: &[i32]) -> MultiDamage {
        let h = self.alloc(v.len());
        self.get_mut(h).copy_from_slice(v);
        h
    }

    /// A new array with the elements of `h`.
    pub fn copy(&mut self, h: MultiDamage) -> MultiDamage {
        let start = self.data.len();
        let (s, n) = (h.start as usize, h.len as usize);
        self.data.extend_from_within(s..s + n);
        MultiDamage {
            start: start as u32,
            len: h.len,
        }
    }

    /// [`DamageArrays::copy`] of a possibly null array.
    pub fn copy_opt(&mut self, h: Option<MultiDamage>) -> Option<MultiDamage> {
        h.map(|h| self.copy(h))
    }

    /// The array a card's multi-damage branch writes its `n` entries into: the card's own
    /// `current` array when it has that length (rewritten in place: a card's array is never
    /// shared, see the module docs), else a new one.
    pub fn card_array(&mut self, current: Option<MultiDamage>, n: usize) -> MultiDamage {
        match current {
            Some(h) if h.len() == n => h,
            _ => self.alloc(n),
        }
    }

    pub fn get(&self, h: MultiDamage) -> &[i32] {
        &self.data[h.start as usize..(h.start + h.len) as usize]
    }

    pub fn get_mut(&mut self, h: MultiDamage) -> &mut [i32] {
        &mut self.data[h.start as usize..(h.start + h.len) as usize]
    }

    /// The buffer's length: arrays built after this point lie past it ([`DamageArrays::truncate`]).
    pub fn mark(&self) -> usize {
        self.data.len()
    }

    /// Drops every array built since `mark`. Only for a caller that restores every handle to
    /// them (the env's `hand_dmg`, which puts each card back as it was).
    pub fn truncate(&mut self, mark: usize) {
        self.data.truncate(mark);
    }

    /// The whole buffer (the env's `hand_dmg` guard compares it).
    pub fn as_raw(&self) -> &[i32] {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays_are_handles_into_one_buffer() {
        let mut d = DamageArrays::new();
        let a = d.alloc(3);
        assert_eq!(d.get(a), [0, 0, 0]);
        d.get_mut(a).copy_from_slice(&[1, 2, 3]);
        let b = d.copy(a);
        assert_ne!(a, b, "a copy is a new array");
        assert_eq!(d.get(b), [1, 2, 3]);
        d.get_mut(a)[0] = 9;
        assert_eq!((d.get(a), d.get(b)), (&[9, 2, 3][..], &[1, 2, 3][..]));
        assert_eq!(d.card_array(Some(a), 3), a, "same length: in place");
        let c = d.card_array(Some(a), 7);
        assert_eq!((c.len(), d.get(c)), (7, &[0; 7][..]), "longer: a new array");
        let mark = d.mark();
        let e = d.from_slice(&[4, 5]);
        assert_eq!(d.get(e), [4, 5]);
        d.truncate(mark);
        assert_eq!(d.as_raw().len(), mark);
        assert_eq!(d.get(b), [1, 2, 3]);
        assert_eq!(d.copy_opt(None), None);
        let empty = d.alloc(0);
        assert!(empty.is_empty() && d.get(empty).is_empty());
    }
}
