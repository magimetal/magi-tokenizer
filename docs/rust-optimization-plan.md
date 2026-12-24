# Rust optimization plan

Baseline: b25adf4. Compare serial Rust with the same Rust build before each change and with released Blood 0.1.0. Keep the crate and build script dependency-free, Rust 1.88 compatible and portable. Do not change token semantics or the table format.

1. Cache repeated 4–128 byte pieces after a whole-token miss. Check all bytes before reuse. Keep counting independent of emitting IDs.
2. Accelerate lowercase ASCII, CJK and numeric scanning. Preserve the scalar path for mixed blocks, Unicode tails and backtracking.
3. Detect long periodic input. Verify every byte and a shared token before copying any cycle.
4. Reduce window hashing and overlap bookkeeping. Keep exact joins and rollback.
5. Compact the whole-piece fallback. Target about seven bytes of scratch per input byte. Preserve leftmost ties, high token IDs and full-width positions.
6. Add opt-in batch and single-document parallel APIs with ordered output and safe boundaries.

## Acceptance

Use fixed inputs for comparisons. Check short calls, varied text and low-reuse cases alongside targeted gains. Retest noisy results. Keep only useful optimizations. Verify exact IDs, counts, decoding, specials, Unicode, append and forced rollback. Run release tests, Clippy, feature builds, startup and memory probes, then unfiltered benchmark with all six encodings. Never save private inputs here.

## Implementation results

All six phases implemented. No new dependencies, table changes or unsafe code. Public
parallel APIs are opt-in. Measurements below use Apple M5 Pro, macOS ARM64, rustc
1.99.1, release builds. Results depend on hardware and workload.

| Phase | Implementation | Check |
|---|---|---|
| 1 | Lazy 128-slot cache of short misses | Same slot, different interior, existing output prefix |
| 2 | Eight-byte ASCII prefix, 16-byte lowercase and digit blocks, CJK prefix scan | Lane tests, mixed Unicode tails, reference sweeps |
| 3 | Verified periodic input and translated join | Partial final cycle, false prefix, forced fallback |
| 4 | Sampled window key and backward overlap scan | Full-byte validation, shared ID and position, rollback |
| 5 | 16-way blocks, packed merge key and token lengths for links | Independent byte oracle, high IDs, ties, padding |
| 6 | Ordered batch and document APIs with scoped threads | All six encodings, no-cut documents and scanner boundary parity |

### Serial Rust comparison

Old and new Rust ran in one process, alternating order over five rounds of at
least 65 ms per function. Count and append used the same 36 public ordinary
cases from `bench/src/main.rs` with `rust/src:bench/src` frozen at `b25adf4`.
Append reused output capacity. All output IDs matched. Median throughput ratios
below compare new Rust with original Rust. Higher than 1 means faster.

| Workload | Count | Encode |
|---|---:|---:|
| Full source | 1.20× | 1.15× |
| Source, 48-byte chunks | 1.24× | 1.15× |
| Source, 256-byte chunks | 1.17× | 1.09× |
| Repeated multilingual | 1.89× | 1.82× |
| Varied multilingual | 0.97× | 0.97× |
| Scanner edges | 1.10× | 1.07× |
| Repetitive long runs | 3.18× | 2.99× |
| Long unrepeated | 1.06× | 1.06× |
| Random CJK | 1.15× | 1.13× |
| All 36 paired rows | 1.18× | 1.12× |

First implementation slowed source encoding. Lazy window storage, short ASCII
prefix handling, an inlined vocabulary lookup and an out-of-line merge on misses
recovered that cost. Varied multilingual text still lost on all four families.
Investigate cache misses and Unicode scanning there before another tuning pass.

### Parallel probe

128 copies of `rust/src/lib.rs` from the baseline, 2,465,152 bytes total.
Median of five 90 ms rounds, eight workers including caller. MiB/s:

| Operation | Serial count | Parallel count | Serial encode | Parallel encode |
|---|---:|---:|---:|---:|
| Concatenated document | 528.2 | 3245.4 | 480.6 | 2918.6 |
| Ordered batch | 487.7 | 3020.8 | 482.5 | 2855.1 |

This compares Rust with itself. Parallel results are not serial wins over Blood.

### Release-driver comparison

Unfiltered `bench` run on working tree based on `b25adf4`, with both private
suites, released embedded Blood 0.1.0 and the same frozen source. All 84
encoding/workload combinations passed, including Unicode and forced fallback.
This is a development measurement, not a release certification.

| Serial Rust / Blood | Count | Encode |
|---|---:|---:|
| Median throughput ratio, 50 timed rows | 0.948× | 0.923× |
| Rust wins, all timed rows | 19/50 | 9/50 |
| Rust wins, public rows | 11/42 | 1/42 |

Rust won both operations on all eight timed fixture and session rows. Blood
still leads overall, especially on varied multilingual and random CJK data.
[Public measurements](../bench/results/rust-optimization.txt) exclude private rows.

Median Rust first count: 0.011 ms across 11 fresh processes. A 16 MiB random
`a`/`b` piece produced 5,732,797 tokens on both paths. Peak RSS measured with
`/usr/bin/time -l`, including input and any output:

| Path | Count | Encode |
|---|---:|---:|
| Windows | 29.22 MiB, 0.29 s | 51.13 MiB, 0.29 s |
| Forced fallback | 133.16 MiB, 0.39 s | 154.44 MiB, 0.40 s |

Fallback arrays request `2N + 80 ceil(N / 16)` bytes. For this piece that is
112 MiB instead of 320 MiB. This 65% reduction concerns scratch, not total RSS.

Validation: regression tests passed on Rust 1.88, 1.90 and stable. Cross-builds
passed for i686, s390x and x86-64 Linux (compile only). Clippy and local crate
packaging passed. No release or tag created.

## Follow-up: stop missing pair lookups earlier

Baseline 560fa66, including its frozen source corpus. Every inserted pair starts
with bit 63 set. Probing past a slot clears its bit. Lookup compares the key
before checking the bit, so even a displaced terminal pair stays reachable.
The table occupies the same space. Tests visit all 896,465 stored pairs and
compare all 65,536 byte pairs per vocabulary with the direct table.

Two interleaved Rust comparisons used the same 36 ordinary workloads and timing
method as above. Across both runs, median improvements were about 3% for count
and append. Varied multilingual improved 20–34%, long unrepeated text 17–28%,
and random CJK 6–56%. Isolated drops on short cl100k source and p50k long
runs did not repeat. [Full public data](../bench/results/rust-terminal-pairs.txt).

Unfiltered release-driver run: 84/84 exact, including both private suites for
every encoding. Across 50 timed rows Rust won 18 counts and 14 encodes against
embedded Blood 0.1.0. Median Rust/Blood ratios were 0.964 and 0.927. Rust won
both operations for all four long unrepeated rows. Blood leads overall.

Rejected and removed two experiments: partial scalar premerging slowed o200k
random CJK by over 20%, and a dense live bitmap slowed cl100k random CJK by
about 10%. Original premerge guards and linked short merge remain unchanged.

## Follow-up: whitespace and short merges

All three scanners check for eight leading ASCII spaces, then skip 32 spaces at
a time. They keep the last space available for backtracking. Each scanner still
applies its own newline and end-of-input rules. A three-byte vocabulary miss
permits at most one merge. A four-byte miss reduces to the same case after its
first merge, if any. Neither needs the general merge arrays.

Two matched Rust runs used the terminal-pair build as baseline and the frozen
560fa66 source corpus. All 36 ordinary cases produced identical IDs each time.
These are medians of throughput ratios, not changes in absolute time.

| New Rust / terminal-pair Rust | Count, runs 1 / 2 | Append, runs 1 / 2 |
|---|---:|---:|
| All 36 cases | 1.026 / 1.026 | 1.028 / 1.038 |
| Full source | 0.980 / 0.979 | 1.011 / 1.048 |
| Repeated multilingual | 1.069 / 1.071 | 1.055 / 1.050 |
| Scanner edges | 1.094 / 1.100 | 1.092 / 1.102 |
| Repetitive long runs | 1.550 / 1.530 | 1.476 / 1.453 |

Full-source counting slowed by about 2%. Smaller scratch arrays with a single
minimum pass and a space probe inside the scalar loop also caused regressions.
Both trials were removed. Of the scanner layouts tested, only the o200k
whitespace handler stays out of line.

Two unfiltered runs against embedded Blood 0.1.0 passed 84/84 checks each,
including both private suites across six encodings. Same binaries and corpus.

| Serial Rust / Blood | Count, runs 1 / 2 | Encode, runs 1 / 2 |
|---|---:|---:|
| Median ratio, 50 timed rows | 1.062 / 1.045 | 1.017 / 1.013 |
| Rust wins, 50 timed rows | 35 / 32 | 29 / 27 |
| Median ratio, 42 public rows | 1.036 / 1.021 | 0.999 / 0.989 |
| Rust wins, 42 public rows | 28 / 24 | 21 / 19 |

Rust led on median count throughput in both runs. Encoding was close: including
private workloads shifted the median from slightly below parity to slightly above.
Blood still led on varied multilingual encoding. Absolute rates varied widely,
especially for cl100k. Use the matched Rust runs to estimate the effect of these
changes, not differences between separate Blood comparisons.
[Public measurements](../bench/results/rust-short-scanner.txt).

Release tests passed on Rust 1.88, 1.90 and stable, including exhaustive checks
of short misses over a 12-byte alphabet and mixed Unicode whitespace boundaries.
Clippy passed. Linux i686 and s390x builds passed (compile only). These are
working-tree results, not release certification.
