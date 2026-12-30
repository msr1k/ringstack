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

fn compare<I: Iterator<Item = bool>, const N: usize>(pushes: I) {
    let mut stack = RingStack::<i32, N>::default();
    // Keep the newest value at the front so truncation evicts the oldest.
    let mut expected = VecDeque::new();
    for (step, push) in pushes.enumerate() {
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
    // Each 12-bit pattern encodes one of 2^12 histories, with 1 for push and 0 for pop.
    for bits in 0..4096 {
        let ops = (0..12).map(|i| bits & (1 << i) != 0);
        compare::<_, 1>(ops.clone());
        compare::<_, 2>(ops.clone());
        compare::<_, 3>(ops.clone());
        compare::<_, 5>(ops);
    }

    // A fixed seed makes failures reproducible across many wraps of a larger buffer.
    let mut seed = 17u32;
    compare::<_, 31>((0..10000).map(|_| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 31 == 1
    }));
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
    let counts = [Cell::new(0), Cell::new(0), Cell::new(0), Cell::new(0)];
    let mut stack = RingStack::<Value<'_>, 2>::default();
    for count in &counts[..3] {
        stack.push(Value(count));
    }
    // Eviction drops the oldest value immediately. A pop transfers ownership to the caller.
    assert_eq!(counts[0].get(), 1);
    let newest = stack.pop().unwrap();
    assert_eq!(counts[2].get(), 0);
    drop(newest);
    drop(stack.pop());
    assert!(stack.is_empty());
    stack.push(Value(&counts[3]));
    drop(stack);
    assert!(counts.iter().all(|count| count.get() == 1));
}
