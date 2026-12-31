# ringstack

`RingStack<T, N>` keeps the last N values in a fixed-capacity stack.
When the stack is full, `push()` returns the oldest value.
Index 0 always refers to the newest value when the stack is nonempty.

## Choosing storage

Use `RingStack` for small histories and `HeapRingStack` for large ones.
Both types share the same stack operations.

### Upgrading from 0.4

`RingStack` now stores all N slots inline.
Large local stacks can overflow the thread stack. For large capacities or
large elements, replace `RingStack::<T, N>::new()` with
`HeapRingStack::<T, N>::new()` and update any explicit type annotations.
`Box::new(RingStack::new())` can still build a large temporary on the stack.

```rust
use ringstack::RingStack;

const EMPTY: RingStack<u32, 16> = RingStack::new();
let mut small = EMPTY;
small.push(1);

#[cfg(feature = "alloc")]
{
    use ringstack::HeapRingStack;

    let mut large = HeapRingStack::<u32, 1_000_000>::new();
    large.push(1);
    assert_eq!(large.peek(), small.peek());
}
```

Both types support `no_std`. The default `alloc` feature provides
`HeapRingStack` and its equivalent constructor `RingStack::new_heap()`.
In a `no_std` program, heap storage requires a global allocator. Disable
default features for a core-only build. The inline layout stays the same
with either setting.

## Example

```rust
use ringstack::RingStack;

let mut history = RingStack::<&str, 3>::new();
for value in ["A", "B", "C"] {
    assert_eq!(history.push(value), None);
}
assert_eq!(history.push("D"), Some("A"));
assert_eq!(history.len(), 3);
assert_eq!(history[0], "D");
assert_eq!(history[1], "C");
assert_eq!(history[2], "B");
assert_eq!(history.get(3), None);
assert_eq!(history.pop(), Some("D"));
assert_eq!(history.peek(), Some(&"C"));
assert!(history.iter().copied().eq(["C", "B"]));
```

Use `pop()` to undo the latest edit or `get(10)` to read a state from
ten frames ago. Both `iter()` and `iter_mut()` visit values newest first.
With a `VecDeque`, you would check the limit and call `pop_back()` before
`push_front()` when full. `RingStack` enforces the limit on every push.

## Collecting and replaying history

`collect()` and `extend()` push values in input order. Stacks of the same
type compare equal when they contain the same values in the same order,
regardless of where the values sit in the buffer.

Both iterators support `.rev()` for oldest-first playback. Their `len()`
counts the values remaining, even when you alternate between ends.
Once exhausted, they stay empty.

```rust
use ringstack::RingStack;

let mut history: RingStack<_, 3> = (1..=10).collect();
assert!(history.iter().copied().eq([10, 9, 8]));
history.extend([11, 12]);
assert_eq!(history.oldest(), Some(&10));
assert!(history.iter().rev().copied().eq([10, 11, 12]));
```

## Editing and consuming history

Use `&history` to read values and `&mut history` to edit them in place.
Iterating over `history` itself moves the values out, newest first.
Stopping early drops the values left in the iterator when it goes out of scope.

```rust
use ringstack::RingStack;

let mut history: RingStack<_, 3> = (1..=3).collect();
assert!(history.is_full());
*history.peek_mut().unwrap() = 4;
*history.get_mut(1).unwrap() = 3;
for value in &mut history {
    *value *= 2;
}
assert!(history.into_iter().eq([8, 6, 2]));
```

## Moving average

When a new sample displaces the oldest one, subtract the returned sample
from the running sum. If there is room, `push()` returns `None`.

```rust
use ringstack::RingStack;

let mut samples = RingStack::<f64, 2>::new();
let mut sum = 0.0;
for (value, expected) in [(10.0, 10.0), (20.0, 15.0), (30.0, 25.0)] {
    sum += value;
    if let Some(old) = samples.push(value) {
        sum -= old;
    }
    assert_eq!(sum / samples.len() as f64, expected);
}
```

## Capacity and cost

- `new()` initializes N slots in O(N) time. Only `HeapRingStack` allocates
  a separate buffer. Moving a `RingStack` can move all N slots.
  `capacity()` returns N and `is_full()` checks whether `len() == N`.
  A zero-capacity stack is both empty and full. Its `push(value)` returns `Some(value)`.
- `clear()` drops all stored values in O(len) time and retains the buffer for reuse.
- `push()`, `pop()`, `peek()`, `oldest()`, `get()` and indexing take O(1) time,
  excluding the cost of dropping a value. Pushes and pops never reallocate
  the buffer. Cloning the stack creates a separate buffer.
- Iterating over all stored values takes O(len) time.
- `get(i)` and `get_mut(i)` return `None` when `i >= len()`. Indexing with `[i]` then panics.
  `peek_mut()` returns `None` when the stack is empty.

Requires Rust 1.57 or later. No external dependencies.

[Changelog](https://github.com/msr1k/ringstack/blob/master/CHANGELOG.md)

## License

The MIT License (MIT)

Copyright (c) 2022 msr1k
