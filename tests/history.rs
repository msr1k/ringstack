use ringstack::RingStack;
use std::collections::VecDeque;

#[test]
fn push_overwrite_returns_the_oldest_value() {
    let mut stack = RingStack::<i32, 2>::new();
    assert_eq!(stack.push_overwrite(10), None);
    assert_eq!(stack.push_overwrite(20), None);
    assert_eq!(stack.push_overwrite(30), Some(10));
    assert!(stack.iter().copied().eq([30, 20]));

    assert_eq!(stack.pop(), Some(30));
    assert_eq!(stack.push_overwrite(40), None);
    assert_eq!(stack.push_overwrite(50), Some(20));
    assert!(stack.iter().copied().eq([50, 40]));
}

#[test]
fn push_overwrite_returns_input_at_zero_capacity() {
    let mut stack = RingStack::<String, 0>::new();
    let returned = stack.push_overwrite(String::from("hello"));
    assert_eq!(returned.as_deref(), Some("hello"));
    assert!(stack.is_empty());
}

#[test]
fn push_still_works_in_for_each() {
    let mut stack = RingStack::<i32, 1>::new();
    [10, 20].into_iter().for_each(|value| stack.push(value));
    assert_eq!(stack.push_overwrite(30), Some(20));
}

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
                stack.push(value);

                // Model the stack with the newest value at the front.
                // At capacity 2, pushing 30 onto [20, 10] drops 10 and leaves [30, 20].
                expected.push_front(value);
                if expected.len() > CAPACITY {
                    expected.pop_back();
                }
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
        assert_eq!(stack.len(), expected.len());
        assert_eq!(stack.is_empty(), expected.is_empty());
        assert_eq!(stack.peek(), expected.front());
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
