use ringstack::RingStack;
use std::collections::VecDeque;

#[test]
fn zero_capacity_stays_empty() {
    // Even the first peek used to panic because there was no slot at index 0.
    let mut stack = RingStack::<i32, 0>::new();
    assert_eq!(stack.peek(), None);
    stack.push(42);
    assert_eq!(stack.len(), 0);
    assert_eq!(stack.get(0), None);
    assert_eq!(stack.pop(), None);
    assert_eq!(stack.iter().next(), None);
    assert_eq!(stack.iter_mut().next(), None);
}

// Replay the same operations on a capacity-N stack and a bounded VecDeque.
// true pushes the step number, false pops. Check both histories after each
// step so a later push cannot hide an earlier mismatch.
fn compare<I: Iterator<Item = bool>, const N: usize>(operations: I) {
    let mut stack = RingStack::<i32, N>::default();
    // Keep the newest value at the front so truncation evicts the oldest.
    let mut expected = VecDeque::new();
    for (step, push) in operations.enumerate() {
        if push {
            stack.push(step as i32);
            expected.push_front(step as i32);
            expected.truncate(N);
        } else {
            assert_eq!(stack.pop(), expected.pop_front());
        }
        assert_eq!(stack.len(), expected.len());
        assert_eq!(stack.is_empty(), expected.is_empty());
        assert_eq!(stack.peek(), expected.front());
        assert!(stack.iter().eq(expected.iter()));
        // Include N to check the first invalid index even when the stack is full.
        for i in 0..=N {
            assert_eq!(stack.get(i), expected.get(i));
        }
        // Position-specific increments expose an iter_mut() that visits slots out of order.
        for (i, value) in stack.iter_mut().enumerate() {
            *value += i as i32 + 1;
        }
        for (i, value) in expected.iter_mut().enumerate() {
            *value += i as i32 + 1;
            assert_eq!(stack[i], *value);
        }
        assert!(stack.iter().eq(expected.iter()));
    }
}

#[test]
fn matches_bounded_deque() {
    // One bit per operation gives all 2^12 histories, including repeated empty pops.
    const STEPS: usize = 12;
    for bits in 0..(1 << STEPS) {
        let ops = (0..STEPS).map(|i| bits & (1 << i) != 0);
        compare::<_, 1>(ops.clone());
        compare::<_, 2>(ops.clone());
        compare::<_, 3>(ops.clone());
        compare::<_, 5>(ops);
    }
}

#[test]
fn matches_bounded_deque_over_many_wraps() {
    // Use a larger, non-power-of-two capacity and a repeatable 10,000-step history.
    const CAPACITY: usize = 31;
    const STEPS: usize = 10_000;

    // Numerical Recipes in C, section 7.1, gives these constants for a
    // linear congruential generator. Wrapping u32 arithmetic computes
    // (state * multiplier + increment) modulo 2^32 without a random-number crate.
    const MULTIPLIER: u32 = 1_664_525;
    const INCREMENT: u32 = 1_013_904_223;
    let mut state = 17u32; // Arbitrary fixed seed so failures are reproducible.
    let operations = (0..STEPS).map(|_| {
        state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
        // Use the high bit for push/pop. The low bit alternates on every step
        // because both constants are odd, so it would never fill the stack.
        state >> (u32::BITS - 1) == 1
    });
    compare::<_, CAPACITY>(operations);
}

#[test]
fn drops_each_value_once() {
    use std::cell::Cell;
    struct Value<'a>(&'a Cell<u8>);
    impl Drop for Value<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    // Each counter follows one value, even when a later push reuses its slot.
    let drop_counts = [Cell::new(0), Cell::new(0), Cell::new(0), Cell::new(0)];
    let [first, second, third, fourth] = &drop_counts;
    let mut stack = RingStack::<Value<'_>, 2>::default();
    stack.push(Value(first));
    stack.push(Value(second));
    assert_eq!(first.get(), 0);

    // Both slots are full. The third push overwrites the first value,
    // so its Drop implementation increments the first counter from 0 to 1.
    stack.push(Value(third));
    assert_eq!(first.get(), 1);
    assert_eq!(second.get(), 0);
    assert_eq!(third.get(), 0);

    // A pop transfers ownership to the caller.
    let newest = stack.pop().unwrap();
    assert_eq!(third.get(), 0);
    drop(newest);
    assert_eq!(third.get(), 1);
    drop(stack.pop());
    assert!(stack.is_empty());
    stack.push(Value(fourth));
    drop(stack);
    assert!(drop_counts.iter().all(|count| count.get() == 1));
}
