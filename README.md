# ringstack

`RingStack<T, N>` keeps the last N values in a fixed-capacity stack.
Pushing onto a full stack drops the oldest value. Index 0 always refers
to the newest value when the stack is nonempty.

## Example

```rust
use ringstack::RingStack;

let mut history = RingStack::<&str, 3>::new();
for value in ["A", "B", "C", "D"] {
    history.push(value);
}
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

## Capacity and cost

- `new()` initializes N slots in a heap-backed buffer in O(N) time.
  At capacity zero, pushes immediately drop their inputs and the stack stays empty.
- `push()`, `pop()`, `peek()`, `get()` and indexing take O(1) time,
  excluding the cost of dropping a value. Pushes and pops never reallocate
  the buffer. Cloning the stack creates a separate buffer.
- Iterating over all stored values takes O(len) time.
- `get(i)` returns `None` when `i >= len()`. Indexing with `[i]` then panics.

Requires Rust 1.57 or later. No external dependencies.

## Changelog

### 0.3.1

- Keep zero-capacity stacks empty across all operations.
- Add `is_empty()` and `Default` without requiring `T: Default`.

### 0.3.0 (2025/03/18)

- Added [`iter_mut()`] and mut version of index accessing.
- Added [`clone()`]

### 0.2.0

- Added [`len()`], [`get()`] methods.
- Implemented [`std::ops::Index`].
- Change [`iter()`] return type

  Changed from `&Option<T>` into `&T` and it iterates only valid elements,
  since it returns reference of `T` not `Option`.

### 0.1.1

Make RingStack [Debug] derived

### 0.1.0

Initial Version


## License

The MIT License (MIT)

Copyright (c) 2022 msr1k
