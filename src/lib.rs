//! `RingStack<T, N>` keeps the last N values in a fixed-capacity stack.
//! Pushing onto a full stack drops the oldest value. Index 0 always refers
//! to the newest value when the stack is nonempty.
//!
//! ## Example
//!
//! ```rust
//! use ringstack::RingStack;
//!
//! let mut history = RingStack::<&str, 3>::new();
//! for value in ["A", "B", "C", "D"] {
//!     history.push(value);
//! }
//! assert_eq!(history.len(), 3);
//! assert_eq!(history[0], "D");
//! assert_eq!(history[1], "C");
//! assert_eq!(history[2], "B");
//! assert_eq!(history.get(3), None);
//! assert_eq!(history.pop(), Some("D"));
//! assert_eq!(history.peek(), Some(&"C"));
//! assert!(history.iter().copied().eq(["C", "B"]));
//! ```
//!
//! Use `pop()` to undo the latest edit or `get(10)` to read a state from
//! ten frames ago. Both `iter()` and `iter_mut()` visit values newest first.
//! With a `VecDeque`, you would check the limit and call `pop_back()` before
//! `push_front()` when full. `RingStack` enforces the limit on every push.
//!
//! ## Capacity and cost
//!
//! - `new()` initializes N slots in a heap-backed buffer in O(N) time.
//!   At capacity zero, pushes immediately drop their inputs and the stack stays empty.
//! - `push()`, `pop()`, `peek()`, `get()` and indexing take O(1) time,
//!   excluding the cost of dropping a value. Pushes and pops never reallocate
//!   the buffer. Cloning the stack creates a separate buffer.
//! - Iterating over all stored values takes O(len) time.
//! - `get(i)` returns `None` when `i >= len()`. Indexing with `[i]` then panics.
//!
//! Requires Rust 1.57 or later. No external dependencies.

use std::ops::{Index, IndexMut};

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

    /// Adds a value, dropping the oldest value if the stack is full.
    ///
    /// If `N` is zero, this immediately drops the incoming value.
    pub fn push(&mut self, val: T) {
        if N == 0 {
            return;
        }
        self.index = (self.index + 1) % N;
        self.len = (self.len + 1).min(N);
        self.buffer[self.index] = Some(val);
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

    /// Borrows the newest value, or returns `None` if the stack is empty.
    pub fn peek(&self) -> Option<&T> {
        self.get(0)
    }

    /// Returns the number of stored values, at most `N`.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the stack holds no values.
    pub fn is_empty(&self) -> bool {
        self.len == 0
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

    /// Iterates over stored values from newest to oldest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        let (a, b) = self.buffer.split_at((self.index + 1).min(N));
        a.iter()
            .rev()
            .chain(b.iter().rev())
            .map_while(Option::as_ref)
    }

    /// Iterates over mutable references from newest to oldest.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let (a, b) = self.buffer.split_at_mut((self.index + 1).min(N));
        a.iter_mut()
            .rev()
            .chain(b.iter_mut().rev())
            .map_while(Option::as_mut)
    }
}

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
        let slot = self
            .physical_index(index)
            .expect("Specified index is out of bounds.");
        self.buffer[slot].as_mut().unwrap()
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
