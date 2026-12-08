// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-array — growable sequence container.
//!
//! [`SigmaArray<T>`] is a dynamic array with explicit capacity control,
//! amortized doubling growth, swap-remove semantics, and instrumentation
//! counters (pushes, resizes, peak capacity) for cache/alloc observability.
#![forbid(unsafe_code)]

use std::fmt;

/// Errors produced by array operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrayError {
    /// Index out of bounds for the current length.
    IndexOutOfBounds { index: usize, len: usize },
    /// Range start exceeds range end or length.
    InvalidRange {
        start: usize,
        end: usize,
        len: usize,
    },
}

impl fmt::Display for ArrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "index {index} out of bounds (len {len})")
            }
            Self::InvalidRange { start, end, len } => {
                write!(f, "invalid range {start}..{end} (len {len})")
            }
        }
    }
}

impl std::error::Error for ArrayError {}

/// Growth/instrumentation statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrayStats {
    /// Total elements ever pushed.
    pub pushes: u64,
    /// Number of capacity doublings.
    pub resizes: u64,
    /// High-water mark of allocated capacity.
    pub peak_capacity: usize,
}

/// A growable array with capacity instrumentation.
pub struct SigmaArray<T> {
    buf: Vec<T>,
    stats: ArrayStats,
}

impl<T> SigmaArray<T> {
    /// Empty array.
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            stats: ArrayStats::default(),
        }
    }

    /// Array with reserved capacity.
    pub fn with_capacity(cap: usize) -> Self {
        let mut a = Self::new();
        a.buf.reserve(cap);
        a.stats.peak_capacity = a.buf.capacity();
        a
    }

    /// Number of elements.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Allocated capacity.
    pub fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// Instrumentation counters.
    pub fn stats(&self) -> ArrayStats {
        self.stats
    }

    /// Append an element, growing capacity as needed.
    pub fn push(&mut self, v: T) {
        if self.buf.len() == self.buf.capacity() {
            self.stats.resizes += 1;
        }
        self.buf.push(v);
        self.stats.pushes += 1;
        self.stats.peak_capacity = self.stats.peak_capacity.max(self.buf.capacity());
    }

    /// Remove and return the last element.
    pub fn pop(&mut self) -> Option<T> {
        self.buf.pop()
    }

    /// Get by index.
    pub fn get(&self, i: usize) -> Option<&T> {
        self.buf.get(i)
    }

    /// Mutable get by index.
    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        self.buf.get_mut(i)
    }

    /// Set by index; errors when out of bounds.
    pub fn set(&mut self, i: usize, v: T) -> Result<(), ArrayError> {
        match self.buf.get_mut(i) {
            Some(slot) => {
                *slot = v;
                Ok(())
            }
            None => Err(ArrayError::IndexOutOfBounds {
                index: i,
                len: self.buf.len(),
            }),
        }
    }

    /// Insert at index, shifting later elements right.
    pub fn insert(&mut self, i: usize, v: T) -> Result<(), ArrayError> {
        if i > self.buf.len() {
            return Err(ArrayError::IndexOutOfBounds {
                index: i,
                len: self.buf.len(),
            });
        }
        self.buf.insert(i, v);
        self.stats.pushes += 1;
        self.stats.peak_capacity = self.stats.peak_capacity.max(self.buf.capacity());
        Ok(())
    }

    /// Remove at index, shifting later elements left.
    pub fn remove(&mut self, i: usize) -> Result<T, ArrayError> {
        if i >= self.buf.len() {
            return Err(ArrayError::IndexOutOfBounds {
                index: i,
                len: self.buf.len(),
            });
        }
        Ok(self.buf.remove(i))
    }

    /// Remove at index without preserving order (O(1) swap-with-last).
    pub fn swap_remove(&mut self, i: usize) -> Result<T, ArrayError> {
        if i >= self.buf.len() {
            return Err(ArrayError::IndexOutOfBounds {
                index: i,
                len: self.buf.len(),
            });
        }
        Ok(self.buf.swap_remove(i))
    }

    /// Drain a range, returning the removed elements.
    pub fn drain(&mut self, start: usize, end: usize) -> Result<Vec<T>, ArrayError> {
        if start > end || end > self.buf.len() {
            return Err(ArrayError::InvalidRange {
                start,
                end,
                len: self.buf.len(),
            });
        }
        Ok(self.buf.drain(start..end).collect())
    }

    /// Sort in place (requires `T: Ord`).
    pub fn sort(&mut self)
    where
        T: Ord,
    {
        self.buf.sort();
    }

    /// Reverse in place.
    pub fn reverse(&mut self) {
        self.buf.reverse();
    }

    /// Iterate over elements.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.buf.iter()
    }

    /// Iterate mutably over elements.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.buf.iter_mut()
    }

    /// Clear all elements, retaining capacity.
    pub fn clear(&mut self) {
        self.buf.clear();
    }

    /// Shrink capacity to fit length.
    pub fn shrink_to_fit(&mut self) {
        self.buf.shrink_to_fit();
        self.stats.peak_capacity = self.stats.peak_capacity.max(self.buf.capacity());
    }
}

impl<T> Default for SigmaArray<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for SigmaArray<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigmaArray")
            .field("len", &self.buf.len())
            .field("capacity", &self.buf.capacity())
            .field("stats", &self.stats)
            .field("items", &self.buf)
            .finish()
    }
}

impl<T> FromIterator<T> for SigmaArray<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut a = Self::new();
        for v in iter {
            a.push(v);
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrange_act_assert_push_growth() {
        let mut a = SigmaArray::new();
        for i in 0..100 {
            a.push(i);
        }
        assert_eq!(a.len(), 100);
        assert!(a.capacity() >= 100);
        assert!(a.stats().resizes > 0);
        assert_eq!(a.stats().pushes, 100);
        assert_eq!(a.get(99), Some(&99));
    }

    #[test]
    fn act_insert_remove_bounds() {
        let mut a: SigmaArray<i32> = (0..5).collect();
        a.insert(2, 99).unwrap();
        assert_eq!(a.get(2), Some(&99));
        assert_eq!(a.remove(2).unwrap(), 99);
        assert_eq!(a.len(), 5);
        assert!(matches!(
            a.set(10, 1),
            Err(ArrayError::IndexOutOfBounds { .. })
        ));
        assert!(matches!(
            a.insert(99, 1),
            Err(ArrayError::IndexOutOfBounds { .. })
        ));
    }

    #[test]
    fn act_swap_remove_and_drain() {
        let mut a: SigmaArray<i32> = vec![1, 2, 3, 4, 5].into_iter().collect();
        assert_eq!(a.swap_remove(1).unwrap(), 2);
        assert_eq!(a.get(1), Some(&5)); // last element swapped into slot
        let drained = a.drain(0, 2).unwrap();
        assert_eq!(drained, vec![1, 5]);
        assert_eq!(a.len(), 2);
        assert!(a.drain(3, 1).is_err());
    }

    #[test]
    fn act_sort_reverse() {
        let mut a: SigmaArray<i32> = vec![5, 3, 8, 1].into_iter().collect();
        a.sort();
        assert_eq!(a.iter().copied().collect::<Vec<_>>(), vec![1, 3, 5, 8]);
        a.reverse();
        assert_eq!(a.iter().copied().collect::<Vec<_>>(), vec![8, 5, 3, 1]);
    }
}
