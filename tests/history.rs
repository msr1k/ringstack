use ringstack::RingStack;
use std::mem::size_of;

mod inline {
    use ringstack::RingStack;
    include!("common/history.rs");
}

#[cfg(feature = "alloc")]
mod heap {
    use ringstack::HeapRingStack as RingStack;
    include!("common/history.rs");
}

#[test]
fn inline_storage_is_const_and_needs_no_clone() {
    struct Value(u32);
    const EMPTY: RingStack<Value, 4> = RingStack::new();
    let mut history = EMPTY;
    history.push(Value(7));
    assert_eq!(history.pop().unwrap().0, 7);
    assert!(size_of::<RingStack<Value, 4>>() >= size_of::<[Option<Value>; 4]>());
}

#[cfg(feature = "alloc")]
#[test]
fn large_heap_stacks_construct_and_clone_on_a_small_stack() {
    use ringstack::HeapRingStack;

    const N: usize = 1_000_000;
    assert_eq!(
        size_of::<HeapRingStack<u32, N>>(),
        size_of::<HeapRingStack<u32, 1>>()
    );

    fn check(mut history: HeapRingStack<u32, N>) {
        assert_eq!(history.capacity(), N);
        history.push(42);
        let mut copy = history.clone();
        assert_eq!(copy.pop(), Some(42));
        assert_eq!(history.peek(), Some(&42));
    }

    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            check(HeapRingStack::new());
            check(RingStack::new_heap());
        })
        .unwrap()
        .join()
        .unwrap();
}
