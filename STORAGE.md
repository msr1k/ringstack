# Choosing a storage type

Use `RingStack<T, N>` for short histories or when you have no allocator.
Use `HeapRingStack<T, N>` for large capacities or large elements.
The benchmarks below show no consistent speed advantage for either type.

## Migrating from v0.4

**Existing code can compile successfully but overflow the thread stack at runtime.**
`RingStack` now stores all N slots inline. If you use a large local
`RingStack` or embed one in a struct, follow the
[migration example](README.md#upgrading-from-04) to switch to
`HeapRingStack` when upgrading.

Passing or returning a `RingStack` by value can move the entire array.
The compiler may eliminate the copy, but this optimization is not guaranteed.
Moving a `HeapRingStack` leaves its buffer in place. Cloning a stack with
nonzero capacity allocates a separate buffer.

Keeping the name `RingStack` for heap storage and adding `InlineRingStack`
would have preserved stack usage for existing callers. It would also have
made the primary type unavailable without an allocator. Using the same
fixed-size array for `RingStack` across all feature configurations keeps
its layout independent of the `alloc` feature.

## Implementation and verification

Both types are aliases for `Stack<T, B, N>`. Each constructor creates a
buffer of exactly N slots. The buffer is private, and both types share
the same operations through slices.

### Inline storage

The constructor initializes the array with `[Self::EMPTY; N]`. Using the
associated constant `EMPTY` avoids requiring `T: Copy`. The alternative
`[const { None }; N]` worked on stable Rust but produced error E0658 on
Rust 1.57.0. The named constant provides the same API without raising the
minimum supported Rust version.

### Heap storage

The constructor calls `Vec::with_capacity(N)`, `resize_with`, and
`into_boxed_slice` in sequence. On Rust 1.57.0, an additional `try_into()`
conversion to `Box<[Option<T>; N]>` preserved the buffer address in our test.
We kept `Box<[Option<T>]>` because the constructor already guarantees the
length and cloning the slice avoids a temporary array of N elements.

### Test coverage

- Both types passed the [shared history tests](tests/common/history.rs).
- The [large-capacity test](tests/history.rs) used both heap constructors
  to create and clone stacks with 1,000,000 slots on a thread with a
  256 KiB stack. It passed in debug and release builds.
- We cross-compiled the library and a `#![no_std]` client for
  `thumbv7em-none-eabi` with default features and with `--no-default-features`.
  We did not test physical hardware or specific allocators.

## Running the benchmark

Run the [benchmark](tools/storage_bench.rs) from the repository root with
a stable Rust toolchain that supports `std::hint::black_box`. Building
the library does not require the benchmark tool.

```sh
cargo build --release
rustc --edition=2021 -O tools/storage_bench.rs --extern ringstack=target/release/libringstack.rlib -o target/storage_bench
target/storage_bench
```

## Benchmark conditions and results

The benchmark ran on Rust 1.95.0 for `x86_64-apple-darwin` on a machine
with four logical CPUs. It used one worker thread with a 32 MiB stack.
Each configuration had one warm-up run and seven timed runs. The order
of the storage types rotated between runs. Each timing shows the median
followed by the minimum and maximum in parentheses.

The one-minute load average was 8.72 at the start of the benchmark.
Other processes competed for CPU time. The timings include timer and
`black_box` overhead. These measurements cover individual operations
and cannot establish application-level speed differences or bottlenecks.

- **Memory.** The element types were `[u64; 1]` and `[u64; 16]`. Body size
  comes from `size_of` and includes any inline slots. Backing storage
  counts only the separate heap buffer. Each slot holds an `Option<T>`
  in `HeapRingStack` and a `T` in `VecDeque`. Neither figure includes
  allocator overhead or temporary storage.
- **Initialization.** Each run created and dropped 131,072 / N containers.
  The table reports the combined time per container. `VecDeque` reserves
  capacity and leaves unused slots uninitialized. When full, the benchmark
  removes the back element before pushing a new one to the front.
- **Push, pop, indexing, and traversal.** Each operation processed 131,072
  elements per run. The table reports time per element. After shifting
  the starting position by half a turn, the benchmark overwrote N elements
  in the full buffer. It read the first word of each value by index and
  again by iteration, then popped all elements. Refilling the buffer was
  outside the timed region. All return-value and checksum checks passed.

| N | T (B) | `Option<T>` (B) | Storage | Body (B) | Backing (B) | Init + drop (ns) | Push (ns) | Pop (ns) | Index (ns) | Scan (ns/item) |
|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 64 | 8 | 16 | inline | 1040 | 0 | 26.79 (16.14–28.45) | 4.72 (4.54–5.69) | 4.51 (4.15–5.22) | 3.11 (2.95–4.08) | 2.17 (1.94–2.99) |
| 64 | 8 | 16 | heap | 32 | 1024 | 163.63 (141.72–259.65) | 4.85 (4.50–6.29) | 4.37 (4.09–5.61) | 3.45 (3.22–4.31) | 2.26 (2.10–2.95) |
| 64 | 8 | 16 | deque | 32 | 512 | 154.26 (147.63–241.30) | 6.25 (5.19–7.36) | 5.76 (5.58–6.36) | 3.46 (2.81–4.01) | 1.48 (1.17–4.44) |
| 8192 | 8 | 16 | inline | 131088 | 0 | 7395.25 (5696.12–37822.31) | 4.21 (3.71–5.44) | 3.95 (3.42–7.88) | 2.43 (2.02–4.51) | 1.20 (0.97–2.66) |
| 8192 | 8 | 16 | heap | 32 | 131072 | 7778.81 (6307.25–25225.12) | 4.83 (3.71–5.62) | 4.34 (3.36–5.04) | 3.44 (2.23–4.03) | 1.51 (1.01–1.72) |
| 8192 | 8 | 16 | deque | 32 | 65536 | 916.00 (734.44–1220.75) | 5.54 (4.32–7.89) | 4.93 (4.83–5.57) | 2.11 (1.67–3.21) | 0.27 (0.23–0.35) |
| 64 | 128 | 136 | inline | 8720 | 0 | 128.67 (106.71–180.89) | 33.66 (32.82–54.79) | 13.48 (13.24–22.35) | 3.05 (2.93–5.18) | 1.91 (1.83–3.36) |
| 64 | 128 | 136 | heap | 32 | 8704 | 170.37 (142.41–358.46) | 45.28 (42.33–61.77) | 10.26 (9.97–16.43) | 3.53 (3.31–4.89) | 2.11 (1.95–3.01) |
| 64 | 128 | 136 | deque | 32 | 8192 | 106.38 (104.60–188.93) | 47.04 (41.26–68.27) | 10.22 (8.81–14.59) | 3.16 (2.73–4.82) | 1.34 (1.18–2.47) |
| 8192 | 128 | 136 | inline | 1114128 | 0 | 52797.81 (47142.88–102718.44) | 36.10 (32.15–43.49) | 16.32 (13.12–17.69) | 5.46 (3.07–9.08) | 3.45 (2.69–5.05) |
| 8192 | 128 | 136 | heap | 32 | 1114112 | 37881.81 (32849.56–118794.56) | 45.87 (41.12–56.06) | 11.59 (9.39–15.91) | 6.48 (3.85–9.51) | 3.71 (2.66–5.27) |
| 8192 | 128 | 136 | deque | 32 | 1048576 | 759.00 (698.56–1641.88) | 46.32 (41.95–82.89) | 11.64 (9.46–14.84) | 4.52 (3.44–11.05) | 2.48 (2.19–5.53) |
