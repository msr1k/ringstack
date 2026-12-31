#![doc = include_str!("../README.md")]

use std::iter::FusedIterator;
use std::ops::{Index, IndexMut, Range};

/// A stack that retains the last `N` values, newest first.
///
/// Index 0 refers to the newest value. Reading or writing `stack[i]` panics
/// when `i >= stack.len()`. Use [`get`](Self::get) for checked access.
/// A stack with zero capacity stays empty.
#[derive(Debug, Clone)]
pub struct RingStack<T, const N: usize> {
    buffer: Vec<Option<T>>,
    index: usize,
    len: usize,
}

impl<T, const N: usize> RingStack<T, N> {
    /// Creates an empty stack and initializes all `N` slots in O(N) time.
    ///
    /// # Panics
    ///
    /// Panics if the buffer would exceed `isize::MAX` bytes.
    pub fn new() -> Self {
        let mut buffer = Vec::with_capacity(N);
        buffer.resize_with(N, || None);
        Self {
            buffer,
            index: 0,
            len: 0,
        }
    }

    /// Adds a value and returns the oldest value if the stack was full.
    ///
    /// Returns `None` if there was room. If `N` is zero, the stack stays
    /// empty and this returns the incoming value as `Some(value)`.
    pub fn push(&mut self, value: T) -> Option<T> {
        if N == 0 {
            return Some(value);
        }
        self.index = (self.index + 1) % N;
        self.len = (self.len + 1).min(N);
        self.buffer[self.index].replace(value)
    }

    /// Removes and returns the newest value, or `None` if the stack is empty.
    pub fn pop(&mut self) -> Option<T> {
        let value = self.buffer.get_mut(self.index)?.take()?;
        self.index = if self.index == 0 {
            N - 1
        } else {
            self.index - 1
        };
        self.len -= 1;
        Some(value)
    }

    /// Drops all stored values, retaining the buffer for reuse.
    pub fn clear(&mut self) {
        while self.pop().is_some() {}
    }

    /// Borrows the newest value, or returns `None` if the stack is empty.
    pub fn peek(&self) -> Option<&T> {
        self.get(0)
    }

    /// Mutably borrows the newest value, or returns `None` if the stack is empty.
    pub fn peek_mut(&mut self) -> Option<&mut T> {
        self.get_mut(0)
    }

    /// Returns the maximum number of values the stack can hold.
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Returns the number of stored values, at most `N`.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the stack holds no values.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` if the stack holds `N` values.
    ///
    /// A zero-capacity stack is both empty and full.
    pub fn is_full(&self) -> bool {
        self.len == N
    }

    fn physical_index(&self, index: usize) -> Option<usize> {
        if index >= self.len {
            return None;
        }
        Some((self.index + N - index) % N)
    }

    /// Borrows the value `index` positions back from the newest value.
    ///
    /// Returns `None` when `index >= self.len()`.
    pub fn get(&self, index: usize) -> Option<&T> {
        self.buffer[self.physical_index(index)?].as_ref()
    }

    /// Mutably borrows the value `index` positions back from the newest value.
    ///
    /// Returns `None` when `index >= self.len()`.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        let slot = self.physical_index(index)?;
        self.buffer[slot].as_mut()
    }

    /// Borrows the oldest value, or returns `None` if the stack is empty.
    pub fn oldest(&self) -> Option<&T> {
        self.iter().next_back()
    }

    // The newest run ends at the current slot. Any remaining values wrap
    // around to the end of the buffer.
    fn occupied_ranges(&self) -> (Range<usize>, Range<usize>) {
        let end = (self.index + 1).min(N);
        let newer = end.saturating_sub(self.len)..end;
        let older_len = self.len - newer.len();
        (newer, N - older_len..N)
    }

    /// Iterates from newest to oldest. Use `.rev()` for oldest first.
    pub fn iter(&self) -> Iter<'_, T> {
        let (newer, older) = self.occupied_ranges();
        Iter(Slots {
            newer: self.buffer[newer].iter(),
            older: self.buffer[older].iter(),
        })
    }

    /// Iterates over mutable references from newest to oldest.
    /// Use `.rev()` for oldest first.
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        let (newer, older) = self.occupied_ranges();
        let (head, tail) = self.buffer.split_at_mut(older.start);
        IterMut(Slots {
            newer: head[newer].iter_mut(),
            older: tail.iter_mut(),
        })
    }
}

// Both runs belong to one buffer, so their combined length fits in usize.
struct Slots<I> {
    newer: I,
    older: I,
}

impl<I: DoubleEndedIterator + ExactSizeIterator> Iterator for Slots<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        self.newer.next_back().or_else(|| self.older.next_back())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.newer.len() + self.older.len();
        (len, Some(len))
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Slots<I> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.older.next().or_else(|| self.newer.next())
    }
}

impl<I: DoubleEndedIterator + ExactSizeIterator> ExactSizeIterator for Slots<I> {}
impl<I: DoubleEndedIterator + ExactSizeIterator + FusedIterator> FusedIterator for Slots<I> {}

/// Iterates over shared references from newest to oldest.
pub struct Iter<'a, T>(Slots<std::slice::Iter<'a, Option<T>>>);

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()?.as_ref()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()?.as_ref()
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}
impl<T> FusedIterator for Iter<'_, T> {}

impl<'a, T, const N: usize> IntoIterator for &'a RingStack<T, N> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Iterates over mutable references from newest to oldest.
pub struct IterMut<'a, T>(Slots<std::slice::IterMut<'a, Option<T>>>);

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()?.as_mut()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<T> DoubleEndedIterator for IterMut<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()?.as_mut()
    }
}

impl<T> ExactSizeIterator for IterMut<'_, T> {}
impl<T> FusedIterator for IterMut<'_, T> {}

impl<'a, T, const N: usize> IntoIterator for &'a mut RingStack<T, N> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

/// Moves values out of a stack from newest to oldest.
/// Dropping the iterator drops any remaining values.
pub struct IntoIter<T, const N: usize>(RingStack<T, N>);

impl<T, const N: usize> Iterator for IntoIter<T, N> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.0.pop()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.0.len();
        (len, Some(len))
    }
}

impl<T, const N: usize> DoubleEndedIterator for IntoIter<T, N> {
    fn next_back(&mut self) -> Option<T> {
        let stack = &mut self.0;
        let oldest = stack.len.checked_sub(1)?;
        let slot = stack.physical_index(oldest)?;
        stack.len -= 1;
        stack.buffer[slot].take()
    }
}

impl<T, const N: usize> ExactSizeIterator for IntoIter<T, N> {}
impl<T, const N: usize> FusedIterator for IntoIter<T, N> {}

impl<T, const N: usize> IntoIterator for RingStack<T, N> {
    type Item = T;
    type IntoIter = IntoIter<T, N>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter(self)
    }
}

impl<T, const N: usize> Extend<T> for RingStack<T, N> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            self.push(value);
        }
    }
}

impl<T, const N: usize> FromIterator<T> for RingStack<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut stack = Self::new();
        stack.extend(iter);
        stack
    }
}

impl<T: PartialEq, const N: usize> PartialEq for RingStack<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<T: Eq, const N: usize> Eq for RingStack<T, N> {}

impl<T, const N: usize> Default for RingStack<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Index<usize> for RingStack<T, N> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("Specified index is out of bounds.")
    }
}

impl<T, const N: usize> IndexMut<usize> for RingStack<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index)
            .expect("Specified index is out of bounds.")
    }
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn reuse_after_empty_pops() {
        let mut stack = RingStack::<i32, 3>::new();
        for _ in 0..5 {
            assert_eq!(stack.pop(), None);
        }
        for i in 1..=10 {
            stack.push(i);
        }
        assert!(stack.iter().copied().eq([10, 9, 8]));
        assert_eq!(stack.get(usize::MAX), None);
        assert_eq!(stack.pop(), Some(10));
        assert_eq!(stack.peek(), Some(&9));
    }

    #[test]
    fn test_multiple_times_of_push_and_pop() {
        let mut s = RingStack::<i32, 3>::new();
        s.push(2);
        s.push(3);
        s.push(4);
        s.push(5);

        assert_eq!(s.peek(), Some(&5));

        assert_eq!(s.pop(), Some(5));
        assert_eq!(s.pop(), Some(4));
        assert_eq!(s.pop(), Some(3));
        assert_eq!(s.pop(), None);
    }

    #[test]
    fn test_iter() {
        let mut s = RingStack::<i32, 3>::new();

        s.push(6);
        s.push(7);
        assert_eq!(s.len(), 2);
        let v: Vec<&i32> = s.iter().collect();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], &7);
        assert_eq!(v[1], &6);

        s.push(8);
        assert_eq!(s.len(), 3);
        let v: Vec<&i32> = s.iter().collect();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], &8);
        assert_eq!(v[1], &7);
        assert_eq!(v[2], &6);

        s.push(9);
        assert_eq!(s.len(), 3);
        let v: Vec<&i32> = s.iter().collect();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], &9);
        assert_eq!(v[1], &8);
        assert_eq!(v[2], &7);

        s.pop();
        assert_eq!(s.len(), 2);
        let v: Vec<&i32> = s.iter().collect();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], &8);
        assert_eq!(v[1], &7);
    }

    #[test]
    fn test_iter_mut() {
        #[derive(Debug, PartialEq)]
        struct I32(i32);

        let mut s = RingStack::<I32, 3>::new();

        s.push(I32(6));
        s.push(I32(7));
        assert_eq!(s.len(), 2);
        let mut v: Vec<&mut I32> = s.iter_mut().collect();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], &I32(7));
        assert_eq!(v[1], &I32(6));

        v[0].0 = 1;
        v[1].0 = 2;

        assert_eq!(v[0], &I32(1));
        assert_eq!(v[1], &I32(2));
    }

    #[test]
    fn test_clone() {
        let mut s = RingStack::<i32, 3>::new();

        s.push(6);
        s.push(7);

        let t = s.clone();

        assert_eq!(s[0], t[0]);
        assert_eq!(s[1], t[1]);
    }

    #[test]
    #[should_panic]
    fn test_index_access() {
        let mut s = RingStack::<i32, 3>::new();

        s.push(100);
        assert_eq!(s[0], 100);
        let _out_of_bounds_access = s[1];
    }

    #[test]
    #[should_panic]
    fn test_index_mut_access() {
        let mut s = RingStack::<i32, 3>::new();

        s.push(100);
        assert_eq!(s[0], 100);

        s[0] = 200;
        assert_eq!(s[0], 200);

        let _out_of_bounds_access = s[1];
    }

    #[test]
    #[should_panic(expected = "Specified index is out of bounds")]
    fn test_index_access_check() {
        let s = RingStack::<i32, 3>::new();
        let _out_of_bounds_access = s[3];
    }
}
