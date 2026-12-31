// Standalone benchmark for stable Rust with std::hint::black_box.
// cargo build --release
// rustc --edition=2021 -O tools/storage_bench.rs --extern ringstack=target/release/libringstack.rlib
use ringstack::{HeapRingStack, RingStack};
use std::{collections::VecDeque, hint::black_box, mem::size_of, time::Instant};

const RUNS: usize = 7;
type Value<const W: usize> = [u64; W];

fn measure<S, const W: usize, const N: usize>(
    new: impl Fn() -> S,
    push: impl Fn(&mut S, Value<W>) -> Option<Value<W>>,
    pop: impl Fn(&mut S) -> Option<Value<W>>,
    index: impl Fn(&S, usize) -> u64,
    scan: impl Fn(&S) -> u64,
) -> [f64; 5] {
    let mut ns = [0.0; 5];
    let batches = 131_072 / N;
    let start = Instant::now();
    for _ in 0..batches {
        let stack = new();
        black_box(&stack);
    }
    ns[0] = start.elapsed().as_nanos() as f64 / batches as f64;

    let sum = |first: usize| (first..first + N).sum::<usize>() as u64;
    let mut stack = new();
    for i in 0..N {
        assert!(push(&mut stack, [i as u64; W]).is_none());
    }
    // Offset both circular buffers by half a turn, then replace N values per batch.
    for i in N..N + N / 2 {
        assert_eq!(push(&mut stack, [i as u64; W]), Some([(i - N) as u64; W]));
    }
    for batch in 0..batches {
        let first = N / 2 + batch * N;
        let mut evicted = 0;
        let start = Instant::now();
        for i in first + N..first + 2 * N {
            evicted += black_box(push(&mut stack, black_box([i as u64; W])).unwrap())[0];
        }
        ns[1] += start.elapsed().as_nanos() as f64;
        assert_eq!(evicted, sum(first));

        let mut indexed = 0;
        let start = Instant::now();
        for i in 0..N {
            indexed += index(&stack, black_box(i));
        }
        ns[3] += start.elapsed().as_nanos() as f64;
        assert_eq!(indexed, sum(first + N));
        assert_eq!(index(&stack, 0), (first + 2 * N - 1) as u64);

        let start = Instant::now();
        let total = scan(black_box(&stack));
        black_box(total);
        ns[4] += start.elapsed().as_nanos() as f64;
        assert_eq!(total, indexed);

        let mut popped = 0;
        let start = Instant::now();
        for _ in 0..N {
            popped += black_box(pop(&mut stack).unwrap())[0];
        }
        ns[2] += start.elapsed().as_nanos() as f64;
        assert_eq!(popped, indexed);
        assert!(pop(&mut stack).is_none());
        for i in first + N..first + 2 * N {
            assert!(push(&mut stack, [i as u64; W]).is_none());
        }
    }
    for t in &mut ns[1..] {
        *t /= (N * batches) as f64;
    }
    ns
}

fn compare<const W: usize, const N: usize>() {
    let value = size_of::<Value<W>>();
    let slot = size_of::<Option<Value<W>>>();
    let sizes = [
        (size_of::<RingStack<Value<W>, N>>(), 0),
        (size_of::<HeapRingStack<Value<W>, N>>(), N * slot),
        (
            size_of::<VecDeque<Value<W>>>(),
            VecDeque::<Value<W>>::with_capacity(N).capacity() * value,
        ),
    ];
    let mut runs = [[[0.0; 5]; RUNS]; 3];
    for run in 0..=RUNS {
        for offset in 0..3 {
            let side = (run + offset) % 3;
            let times = match side {
                0 => measure::<_, W, N>(
                    RingStack::<_, N>::new,
                    RingStack::push,
                    RingStack::pop,
                    |s, i| s[i][0],
                    |s| s.iter().map(|v| v[0]).sum(),
                ),
                1 => measure::<_, W, N>(
                    HeapRingStack::<_, N>::new,
                    HeapRingStack::push,
                    HeapRingStack::pop,
                    |s, i| s[i][0],
                    |s| s.iter().map(|v| v[0]).sum(),
                ),
                _ => measure::<_, W, N>(
                    || VecDeque::with_capacity(N),
                    |q, v| {
                        let old = if q.len() == N { q.pop_back() } else { None };
                        q.push_front(v);
                        old
                    },
                    VecDeque::pop_front,
                    |s, i| s[i][0],
                    |s| s.iter().map(|v| v[0]).sum(),
                ),
            };
            if run > 0 {
                runs[side][run - 1] = times;
            }
        }
    }
    for (i, name) in ["inline", "heap", "deque"].iter().enumerate() {
        let (body, backing) = sizes[i];
        print!("| {N} | {value} | {slot} | {name} | {body} | {backing} |");
        for op in 0..5 {
            let mut times = runs[i].map(|sample| sample[op]);
            times.sort_by(f64::total_cmp);
            print!(
                " {:.2} ({:.2}–{:.2}) |",
                times[RUNS / 2],
                times[0],
                times[RUNS - 1]
            );
        }
        println!();
    }
}

fn main() {
    println!("| N | T (B) | `Option<T>` (B) | Storage | Body (B) | Backing (B) | Init + drop (ns) | Push (ns) | Pop (ns) | Index (ns) | Scan (ns/item) |");
    println!("|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            compare::<1, 64>();
            compare::<1, 8192>();
            compare::<16, 64>();
            compare::<16, 8192>();
        })
        .unwrap()
        .join()
        .unwrap();
}
