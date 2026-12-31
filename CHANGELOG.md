# Changelog

## Unreleased

- Added `capacity()`, `is_full()`, `clear()`, `get_mut()` and `peek_mut()`.
- `for` loops now visit values newest first by shared reference, by mutable
  reference or by value.
- `iter()` and `iter_mut()` support reverse traversal, report the exact
  remaining length and stay exhausted after returning `None`.
- Added `oldest()`, `FromIterator` and `Extend`. Stacks now support
  `PartialEq` and `Eq` based on the stored history.

- **Breaking change.** `push(value)` now returns `Option<T>`. It returns
  `None` when there is room, `Some(oldest)` when full, and `Some(value)`
  at zero capacity. Calls like `stack.push(value);` still work.
  If a closure must return `()`, change `for_each(|v| stack.push(v))`
  to `for_each(|v| { stack.push(v); })`.

## 0.3.1

- Zero-capacity stacks now stay empty across all operations.
- Added `is_empty()` and implemented `Default` without requiring `T: Default`.

## 0.3.0 (2025/03/18)

- Added `iter_mut()` and mutable indexing.
- Added `clone()`.

## 0.2.0

- Added `len()` and `get()`.
- Implemented `std::ops::Index`.
- Changed `iter()` to yield `&T` instead of `&Option<T>`. It now skips unused slots.

## 0.1.1

- Derived `Debug` for `RingStack`.

## 0.1.0

- Initial release.
