use ringstack::RingStack;
use std::collections::VecDeque;

#[test]
fn push_returns_the_oldest_value() {
    let mut stack = RingStack::<i32, 2>::new();
    assert_eq!(stack.push(10), None);
    assert_eq!(stack.push(20), None);
    assert_eq!(stack.push(30), Some(10));
    assert!(stack.iter().copied().eq([30, 20]));

    assert_eq!(stack.pop(), Some(30));
    assert_eq!(stack.push(40), None);
    assert_eq!(stack.push(50), Some(20));
    assert!(stack.iter().copied().eq([50, 40]));
}

#[test]
fn push_returns_input_at_zero_capacity() {
    let mut stack = RingStack::<String, 0>::new();
    let returned = stack.push(String::from("hello"));
    assert_eq!(returned.as_deref(), Some("hello"));
    assert!(stack.is_empty());
}

#[test]
fn zero_capacity_stays_empty() {
    // Even the first peek used to panic because there was no slot at index 0.
    let mut stack = RingStack::<i32, 0>::new();
    assert_eq!(stack.peek(), None);
    stack.clear();
    assert_eq!(stack.peek_mut(), None);
    assert_eq!(stack.get_mut(usize::MAX), None);
    stack.push(42);
    assert_eq!(stack.len(), 0);
    assert_eq!(stack.get(0), None);
    assert_eq!(stack.pop(), None);
    assert_eq!(stack.iter().next(), None);
    assert_eq!(stack.iter_mut().next(), None);
    assert!(stack.is_full());
    assert_eq!(stack.into_iter().next_back(), None);
}

#[derive(Clone, Copy, Debug)]
enum Operation {
    Push(i32),
    Pop,
}

fn compare_with_deque<const CAPACITY: usize>(operations: &[Operation]) {
    let mut stack = RingStack::<i32, CAPACITY>::default();
    let mut expected = VecDeque::new();

    for (step, &operation) in operations.iter().enumerate() {
        match operation {
            Operation::Push(value) => {
                // Model the stack with the newest value at the front.
                // At capacity 2, pushing 30 onto [20, 10] returns 10 and leaves [30, 20].
                expected.push_front(value);
                let evicted = if expected.len() > CAPACITY {
                    expected.pop_back()
                } else {
                    None
                };
                assert_eq!(
                    stack.push(value),
                    evicted,
                    "capacity {}, step {}",
                    CAPACITY,
                    step
                );
            }
            Operation::Pop => {
                assert_eq!(
                    stack.pop(),
                    expected.pop_front(),
                    "capacity {}, step {}",
                    CAPACITY,
                    step
                );
            }
        }

        // Check immediately so a later push cannot hide a mismatch.
        assert_eq!(stack.capacity(), CAPACITY);
        assert_eq!(stack.is_full(), expected.len() == CAPACITY);
        assert_eq!(stack.len(), expected.len());
        assert_eq!(stack.is_empty(), expected.is_empty());
        assert_eq!(stack.peek(), expected.front());
        assert_eq!(stack.oldest(), expected.back());
        assert_eq!(stack.iter().len(), expected.len());
        assert!(stack.iter().rev().eq(expected.iter().rev()));
        assert!(
            stack.iter().eq(expected.iter()),
            "capacity {}, step {}, after {:?}: expected {:?}, got {:?}",
            CAPACITY,
            step,
            operation,
            expected,
            stack.iter().collect::<Vec<_>>()
        );

        // Include the first out-of-bounds index even when the stack is full.
        for index in 0..=CAPACITY {
            assert_eq!(stack.get(index), expected.get(index));
            assert_eq!(stack.get_mut(index), expected.get_mut(index));
        }

        // Add 1 to the newest value, 2 to the next, and so on.
        // [30, 20] must become [31, 22]. Reversed traversal would give [32, 21].
        for (index, value) in stack.iter_mut().enumerate() {
            *value += index as i32 + 1;
        }
        for index in 0..expected.len() {
            expected[index] += index as i32 + 1;
            assert_eq!(
                stack[index], expected[index],
                "capacity {}, step {}, index {} after iter_mut",
                CAPACITY, step, index
            );
        }
        assert!(stack.iter().eq(expected.iter()));
    }
}

#[test]
fn matches_bounded_deque() {
    // Each bit selects one operation. Try all 2^12 histories, including 12 empty pops.
    const STEPS: usize = 12;
    for bits in 0..(1 << STEPS) {
        let operations: Vec<_> = (0..STEPS)
            .map(|step| {
                if bits & (1 << step) != 0 {
                    Operation::Push(step as i32)
                } else {
                    Operation::Pop
                }
            })
            .collect();

        compare_with_deque::<0>(&operations);
        compare_with_deque::<1>(&operations);
        compare_with_deque::<2>(&operations);
        compare_with_deque::<3>(&operations);
        compare_with_deque::<5>(&operations);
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
    let operations: Vec<_> = (0..STEPS)
        .map(|step| {
            state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
            // Use the high bit for push/pop. The low bit alternates on every step
            // because both constants are odd, so it would never fill the stack.
            if state >> (u32::BITS - 1) == 1 {
                Operation::Push(step as i32)
            } else {
                Operation::Pop
            }
        })
        .collect();
    compare_with_deque::<CAPACITY>(&operations);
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

    // The caller owns the evicted value until it drops it.
    let oldest = stack.push(Value(third)).unwrap();
    assert_eq!(first.get(), 0);
    drop(oldest);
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

#[test]
fn both_ends_share_the_remaining_wrapped_history() {
    fn assert_fused<I: std::iter::FusedIterator>(_: &I) {}

    let mut stack: RingStack<_, 5> = (1..=7).collect();
    assert_eq!(stack.pop(), Some(7));
    assert!(stack.iter().rev().copied().eq([3, 4, 5, 6]));

    {
        let mut iter = stack.iter();
        assert_fused(&iter);
        assert_eq!(iter.len(), 4);
        assert_eq!(iter.next(), Some(&6));
        assert_eq!(iter.next_back(), Some(&3));
        assert_eq!(iter.len(), 2);
        assert_eq!(iter.next(), Some(&5));
        assert_eq!(iter.next_back(), Some(&4));
        assert_eq!(iter.len(), 0);
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next_back(), None);
        assert_eq!(iter.next(), None);
    }

    {
        let mut iter = stack.iter_mut();
        assert_fused(&iter);
        let oldest = iter.next_back().unwrap();
        let newest = iter.next().unwrap();
        std::mem::swap(oldest, newest);
        assert_eq!(iter.len(), 2);
        *iter.next_back().unwrap() += 10;
        *iter.next().unwrap() += 20;
        assert_eq!(iter.len(), 0);
        assert_eq!(iter.next_back(), None);
        assert_eq!(iter.next(), None);
    }
    assert!(stack.iter().copied().eq([3, 25, 14, 6]));

    let mut iter = stack.into_iter();
    assert_fused(&iter);
    assert_eq!(iter.next_back(), Some(6));
    assert_eq!(iter.next(), Some(3));
    assert_eq!(iter.len(), 2);
    assert_eq!(iter.next_back(), Some(14));
    assert_eq!(iter.next(), Some(25));
    assert_eq!(iter.len(), 0);
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next_back(), None);
}

#[test]
fn collect_and_extend_compare_by_history() {
    fn assert_eq_trait<T: Eq>(_: &T) {}

    let history: RingStack<_, 3> = (1..=10).collect();
    assert_eq_trait(&history);
    assert!(history.iter().copied().eq([10, 9, 8]));

    let mut other = RingStack::new();
    other.push(8);
    other.extend([9, 10]);
    assert_eq!(history, other);
    assert_ne!(history, [8, 10, 9].into_iter().collect());
    other.pop();
    assert_ne!(history, other);

    let mut empty = (1..=3).collect::<RingStack<_, 0>>();
    empty.extend([4, 5]);
    assert_eq!(empty, RingStack::new());
    assert_eq!(empty.iter().len(), 0);
    assert_eq!(empty.iter_mut().next_back(), None);
}

#[test]
fn wrapped_history_supports_mutation_and_for_loops() {
    let mut stack: RingStack<_, 3> = (1..=4).collect();
    *stack.peek_mut().unwrap() = 40;
    *stack.get_mut(2).unwrap() = 20;
    stack[1] = 30;
    assert_eq!(stack.get_mut(usize::MAX), None);

    let mut values = Vec::new();
    for &value in &stack {
        values.push(value);
    }
    assert_eq!(values, [40, 30, 20]);

    let mut sum = 0;
    for value in &mut stack {
        sum += *value;
        *value = sum;
    }
    values.clear();
    for value in stack {
        values.push(value);
    }
    assert_eq!(values, [40, 70, 90]);
}

#[test]
fn clear_and_partial_owned_iteration_drop_remaining_values() {
    use std::cell::Cell;
    struct CountDrop<'a>(&'a Cell<usize>);
    impl Drop for CountDrop<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    let drops = Cell::new(0);
    let mut stack: RingStack<_, 3> = (0..4).map(|_| CountDrop(&drops)).collect();
    assert_eq!(drops.get(), 1);
    stack.clear();
    stack.clear();
    assert_eq!(drops.get(), 4);
    assert!(stack.is_empty());
    assert!(!stack.is_full());
    assert_eq!(stack.capacity(), 3);

    stack.extend((0..3).map(|_| CountDrop(&drops)));
    let mut iter = stack.into_iter();
    let newest = iter.next().unwrap();
    drop(iter);
    assert_eq!(drops.get(), 6);
    drop(newest);
    assert_eq!(drops.get(), 7);
}
