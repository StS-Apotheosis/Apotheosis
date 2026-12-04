//! Java: (none) — a small vector that keeps up to `N` elements inline and spills to the heap
//! beyond that (DESIGN §11 "Allocation strategy": `SmallVec` buffers sized from fuzz
//! statistics, without a dependency). Used for the card lists an action holds
//! (`cards::HeldCards`: Armaments', Dual Wield's and Exhume's), so the select path does not
//! allocate for up to `N` cards. The per-monster damage arrays, whose length has no small bound
//! (spawns), live in `Game::damage_arrays` instead (`crate::damage_arrays`).

use std::fmt;
use std::ops::Deref;

/// Up to `N` `Copy` values inline, a `Vec` beyond. Equality, `Debug` and iteration see only the
/// elements, never where they are stored.
#[derive(Clone)]
pub struct InlineVec<T: Copy + Default, const N: usize> {
    len: usize,
    inline: [T; N],
    /// Holds every element once the length has exceeded `N` (its capacity is kept by `clear`).
    heap: Vec<T>,
}

impl<T: Copy + Default, const N: usize> InlineVec<T, N> {
    pub fn new() -> Self {
        InlineVec {
            len: 0,
            inline: [T::default(); N],
            heap: Vec::new(),
        }
    }

    /// `n` copies of `v`.
    pub fn filled(v: T, n: usize) -> Self {
        let mut s = Self::new();
        for _ in 0..n {
            s.push(v);
        }
        s
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.heap.clear();
    }

    pub fn push(&mut self, v: T) {
        if self.len < N && self.heap.is_empty() {
            self.inline[self.len] = v;
        } else {
            if self.heap.is_empty() {
                self.heap.extend_from_slice(&self.inline[..self.len]);
            }
            self.heap.push(v);
        }
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[T] {
        if self.heap.is_empty() {
            &self.inline[..self.len]
        } else {
            &self.heap
        }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        if self.heap.is_empty() {
            &mut self.inline[..self.len]
        } else {
            &mut self.heap
        }
    }
}

impl<T: Copy + Default, const N: usize> Default for InlineVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default, const N: usize> Deref for InlineVec<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<'a, T: Copy + Default, const N: usize> IntoIterator for &'a InlineVec<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<T: Copy + Default + PartialEq, const N: usize> PartialEq for InlineVec<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Default + Eq, const N: usize> Eq for InlineVec<T, N> {}

impl<T: Copy + Default + fmt::Debug, const N: usize> fmt::Debug for InlineVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: Copy + Default, const N: usize> From<&[T]> for InlineVec<T, N> {
    fn from(s: &[T]) -> Self {
        let mut v = Self::new();
        for &x in s {
            v.push(x);
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::InlineVec;

    #[test]
    fn spills_and_compares_by_elements() {
        let mut a: InlineVec<i32, 2> = InlineVec::new();
        a.push(1);
        a.push(2);
        assert_eq!(a.as_slice(), [1, 2]);
        a.push(3);
        assert_eq!(a.as_slice(), [1, 2, 3]);
        let b: InlineVec<i32, 2> = InlineVec::from(&[1, 2, 3][..]);
        assert_eq!(a, b);
        a.clear();
        assert!(a.is_empty());
        a.push(7);
        assert_eq!(a.as_slice(), [7]);
        assert_eq!(format!("{a:?}"), "[7]");
        a.as_mut_slice()[0] = 8;
        assert_eq!(&a[..], [8]);
        assert_eq!((&a).into_iter().copied().collect::<Vec<_>>(), [8]);
        assert_eq!(InlineVec::<f32, 4>::filled(0.5, 3).as_slice(), [0.5; 3]);
    }
}
