# magi-tokenizer in Blood

Native Blood 0.0.30. No Rust library, subprocess, FFI, or third-party package required.
Rust remains available as reference and benchmark driver. Blood is pre-alpha;
see [upstream safety notes](https://github.com/anomalyco/blood/blob/v0.0.30/.github/SECURITY.md).

## Install

If your app uses Blood 0.0.30, choose a commit from `main` that includes the
Blood 0.0.30 upgrade. To print the full commit ID at the tip of `main`, run:

```sh
git ls-remote https://github.com/magimetal/magi-tokenizer.git refs/heads/main
```

Once `main` includes the upgrade, use the first field of that output in place
of `FULL_COMMIT_SHA`:

```sh
blood pkg add https://github.com/magimetal/magi-tokenizer.git --rev=FULL_COMMIT_SHA --path=blood --name=magi_tokenizer
```

If your app uses Blood 0.0.27, install the published version:

```sh
blood pkg add https://github.com/magimetal/magi-tokenizer.git --tag=blood-v0.2.2 --path=blood --name=magi_tokenizer
```

Blood reserves `blood` as a package name. Use `--name=magi_tokenizer` and keep
`package.lock`. No install scripts or capability grants needed.
The package claims only `magi_tokenizer`, so your app can own `magi.*`.

```blood
namespace demo

pub fn main() -> u8 fails { Malformed } {
    let m = magi_tokenizer.Tokenizer.new()?
    let ids = m.encode_ordinary("Hello, world!")
    if ids != [13225, 11, 2375, 0] { return 1 }
    if m.decode(ids) != .Some("Hello, world!") { return 1 }
    0
}
```

`new()?` uses o200k_base. For other encodings, call
`magi_tokenizer.Tokenizer.for_encoding(.Cl100kBase)?`. The package contains four
rank streams and Unicode 16 classes. Initialization decodes the selected
stream and builds lookup tables in memory. `Malformed` reports invalid data.
Build once, reuse for successive calls. No files or network needed.

On Apple M5 Pro, default initialization plus first count took 44 ms
(median of 11 processes, 29.39 MiB peak resident memory). The six-encoding
example executable was 3.8 MiB. For low startup latency, see optional
[file loading](#fast-startup-with-immutable-vocabulary-files).

## Local estimates for GPT-6.2 and GPT-6.3

For `gpt-6.2-sol`, `gpt-6.2-astra` and `gpt-6.3-astra`, count ordinary text:

```blood
let m = magi_tokenizer.Tokenizer.for_encoding(.O200kBase)?
let estimate = m.count_ordinary(text)
```

[Eight samples](https://github.com/magimetal/magi-tokenizer/blob/main/docs/gpt-6-estimates.md)
match OpenAI's GPT-6.x tokenizer. This does not confirm any of the three route
encodings or include request framing. Your app chooses the model and window.

## Migrate from 0.1.x

Version 0.2.0 renames the package and namespace from `magi` to
`magi_tokenizer`. No alias for the old name. Token IDs, counts, decoding,
encodings and method signatures are unchanged.

1. Run `blood pkg remove magi`.
2. Add `magi_tokenizer` using the [install command for your Blood version](#install).
   On Blood 0.0.30, pin a `main` commit that includes the upgrade.
3. Change qualified names:

```blood
let m = magi.Tokenizer.new()?            // 0.1.x
let m = magi_tokenizer.Tokenizer.new()?  // 0.2.0
```

The old release stays available under its old name:
`--tag=blood-v0.1.1 --path=blood --name=magi`. An app that defines its own
`magi.*` packages cannot install it.

## Build from source

Run at repository root with Blood 0.0.30. Use Apple Clang 17+ or upstream
Clang 18+ on macOS arm64, Clang 18+ on Linux arm64, and Clang 16+ on Linux
x86-64. Set `BLOOD_CC` if the default `clang` is too old. On Debian 12
arm64, install `clang-19` and `lld-19` and use `BLOOD_CC=clang-19`.

After upgrading an existing checkout to Blood 0.0.30, run `blood load .` once
to rebuild the local store.

```sh
blood check && blood lint && blood test --release
blood build demo.main --release -o .blood/demo && .blood/demo
blood build magi_cli.main --release -o blood/tokenizer
printf %s 'Hello, world!' | blood/tokenizer encode-embedded o200k_base
# [13225,11,2375,0]
```

See [NOTICE](NOTICE) and [LICENSE](LICENSE) for attribution and terms.

## Verify on another host

After building CLI, compare embedded tables against references without timing:

~~~sh
MAGI_TOKENIZER_BLOOD=blood MAGI_TOKENIZER_BLOOD_EMBEDDED=1 BLOOD_THREADS=4 \
  cargo run --release --manifest-path bench/Cargo.toml -- verify
~~~

Use a trusted build directory. Leave `MAGI_TOKENIZER_BLOOD_BASELINE` unset
unless both executables support this verification protocol. Add a substring
such as `o200k/source` for a focused check. Missing Blood directory, missing
verification response or zero matching workloads causes an error.

With public inputs, expect 72 encoding/workload combinations across six
encodings. Checks include token IDs, counts, decoding, scanner boundaries,
special-token policies, Unicode sweeps and forced fallback. Ordinary checks
also compare ordered batches or single-document parallel results against
serial results. No corpus files are written. Run full timed benchmark with
private fixtures before release. Cross-compiling intermediate code alone
does not verify runtime behavior on another host.

## Library

Inside this workspace, use `Dep { name: "magi_tokenizer" }`. Serial methods need no services.

```blood
let m = magi_tokenizer.Tokenizer.new()?
let ids = m.encode_ordinary("Hello, world!")
let n = m.count_ordinary("Hello, world!")
let text = m.decode(ids)
```

| Encoding | Blood variant | Optional export |
|---|---|---|
| o200k_base | .O200kBase | o200k_base.bin |
| o200k_harmony | .O200kHarmony | o200k_base.bin |
| cl100k_base | .Cl100kBase | cl100k_base.bin |
| r50k_base | .R50kBase | r50k_base.bin |
| p50k_base | .P50kBase | p50k_base.bin |
| p50k_edit | .P50kEdit | p50k_base.bin |

* `m.pieces(text)` returns a cursor. Call `next()` for borrowed text pieces.
* `encode_ordinary` treats special spellings as text. `encode_ordinary_into(text, mut ids)` appends to caller storage.
* `encode_with_special_tokens` recognizes every special. `encode_allowing_special(text, allowed)` recognizes only listed names; unknown names have no effect.
* `encode(text, allowed)` returns a result. First disallowed special → `DisallowedSpecialToken` with `token` spelling and `position` in UTF-8 bytes.
* Replace `encode` with `count` for each mode except `_into`. Count does not build an output list.
* `token_bytes(id)` and `decode_bytes(ids)` return `.None` for unknown IDs. `decode(ids)` also rejects invalid UTF-8.
* Read `m.encoding().ordinary_token_count()` and `m.special_tokens()` for vocabulary metadata.

### Optional workspace adapters

The Git dependency above needs no host services. In this repository, add
`Dep { name: "magi_host" }` alongside `Dep { name: "magi_tokenizer" }` to use the
[filesystem and worker adapters](../extras/host/). File operations need
`std.sys.Fs`. Parallel operations need `std.tasks.Tasks`. See the
[CLI](../tools/cli/) for service wiring.

If your app already has trusted MAGI3 or MAGI4 bytes, use the core library
directly. `magi_tokenizer.Tokenizer.from_snapshot(encoding, move bytes, move classes)?`
takes ownership. `magi_tokenizer.Tokenizer.from_vocabulary(encoding, bytes, move classes)?`
borrows the vocabulary. Both own the Unicode bytes from `magi_tokenizer.unicode_bytes()?`.

### Fast startup with immutable vocabulary files

Optional file loading trades deployment complexity for faster initialization.
Export with `blood/tokenizer prepare blood/tables`. This uses packaged data,
not Rust files. Readers accept trusted MAGI3 and MAGI4 data. Export creates
MAGI4 with IDX1. Do not export into a live mapped directory.

Use `magi_host.open(dir, encoding)?` for owned snapshots. To avoid reading
the whole vocabulary on first use, map a **trusted, immutable regular file**
and lend its bytes to `magi_host.from_vocabulary`. Match the file to the
encoding. This adapter reads `unicode.bin` from the same directory.
The caller owns the mapping. Do not write, truncate or regenerate the file
while mapped. A change to the file can invalidate lookups or crash the
process. Prepare updates in a separate directory.

~~~blood
let path = std.path.OsPath.from_str("blood/tables/o200k_base.bin")
let file = std.sys.Fs.mmap_ro_os(path)?
defer std.ReadMap.close(move file)?
let m = magi_host.from_vocabulary("blood/tables", .O200kBase, file.view_of())?
let count = m.count_ordinary("Hello, world!")
~~~

The close operation can fail with `std.os.Errno`. Keep tokenizer, borrowed
token bytes and worker calls inside mapping lifetime. Borrowed mode trusts
the optional `IDX1` section in MAGI4 exports. It copies 256 single-byte
ranks (1 KiB) and reads two-byte ranks and token lengths directly from
mapped bytes. Older tables without this section rebuild indices at open.
Existing MAGI4 readers stop at the last token offset. Extra storage:
263,172 bytes plus one byte per ordinary rank slot per vocabulary.

~~~sh
blood/tokenizer startup-mapped blood/tables
echo 'Hello, world!' | blood/tokenizer encode-mapped blood/tables o200k
MAGI_TOKENIZER_BLOOD=blood MAGI_TOKENIZER_BLOOD_MAPPED=1 BLOOD_THREADS=4 \
  cargo run --release --manifest-path bench/Cargo.toml -- verify
~~~

For both `verify` and `bench`, `MAGI_TOKENIZER_BLOOD_EMBEDDED` selects the
in-memory constructor. If unset, `MAGI_TOKENIZER_BLOOD_MAPPED` selects mapped
mode for the current executable only. Set `MAGI_TOKENIZER_BLOOD_BASELINE=blood/tokenizer`
to compare it with the same binary in owned mode. Set
`MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED=1` to map the baseline too.
Unset either mapped flag to turn it off. Even `0` selects mapped mode.

## One large document

Use `magi_host.encode_ordinary_parallel(m, text)` or
`magi_host.count_ordinary_parallel(m, text)` inside
`provide { std.tasks.PoolTasks }`. Both treat special spellings as ordinary text. Existing
serial methods and special-token policies are unchanged.

Each worker gets a contiguous span. The planner targets at least 32 KiB per
span and searches up to 1 KiB forward for a scanner boundary. If a search
fails, adjacent spans stay together. Inputs under 64 KiB, one-worker pools
and documents without safe cuts use serial processing. Encoding combines
worker outputs in order, temporarily holding both partial and final lists.
Counting adds only per-span counts.

[Single-document measurements](../bench/results/document-results.txt) compare four workers
against serial Blood on the same inputs. Across eight source and multilingual
rows, median speedups were 3.62× for counting and 3.47× for encoding. Four
separator-free CJK rows used serial fallback and do not enter these medians.
Timing includes planning and output assembly. Rust columns are single-threaded.
Optional private fixtures were unavailable.

```sh
BLOOD_THREADS=4 MAGI_TOKENIZER_SOURCE=rust/src:bench/src \
  MAGI_TOKENIZER_BLOOD=blood MAGI_TOKENIZER_BLOOD_EMBEDDED=1 MAGI_TOKENIZER_BLOOD_DOCUMENT=1 \
  cargo run --release --manifest-path bench/Cargo.toml -- bench source_1MiB
```

Use filters `multilingual` and `random_cjk_ineligible` for the other rows.
Document columns measure only ordinary workloads with one input. Use batch
mode below for independent inputs.

## Parallel batches

Use `magi_host.encode_ordinary_batch(m, texts)` or `magi_host.count_ordinary_batch(m, texts)` for
independent documents. Both take `[str]`, preserve order and need `std.tasks.Tasks`.
Provide `std.tasks.PoolTasks` once at program root. Workers borrow vocabulary
tables. Each document gets its own output. Empty input returns an empty vector.
Do not split one document into arbitrary chunks: token boundaries can change.

To benchmark, add `BLOOD_THREADS=4 MAGI_TOKENIZER_BLOOD_BATCH=1` to the
comparison command below. Batch columns apply only to multi-document ordinary
workloads. Before timing, benchmark checks every document's IDs and count in
input order. Timing includes dispatch, output allocation and disposal, not
process startup or table loading.

[Four-worker results](../bench/results/batch-results.txt): median 3.37× count and 2.56× encode
versus updated serial Blood across 20 eligible workloads. For single-document
random CJK, o200k encoding rose from 105.1 to 121.0 MiB/s versus commit
`b5d1195`. Optional private fixtures were unavailable. Measurements use
the machine and timing protocol below, not a parallel Rust comparison.

## Embedded performance

[Public comparison](../bench/results/package-results.txt), Apple M5 Pro, Blood 0.0.19:
after initialization, embedded and owned file-backed throughput differed by
less than 1% at the median across 42 rows. Individual runs varied: embedded
r50k long-run encoding was 37% slower than owned, then 5% faster on repeat.
Embedded Blood beat Rust on all 42 rows in this run, with median ratios of
1.32× for count and 1.35× for encode. Embedded and mapped modes matched
all 72 public reference cases. Private workloads were unavailable.

## Performance design

* Lookup hits and two-byte misses bypass merge buffers. Up to 24 bytes,
  shift adjacent ranks in small stack arrays. For 25–128 bytes, reduce eight
  ranks at once with Blood SIMD. Each priority packs rank above original slot
  number, so equal ranks select leftmost pair. Up to 64 initial parts fit in
  one live-slot mask. Larger lists use links and refresh only blocks containing
  changed edges. Larger windows and fallback use the byte-only tournament.
* After a scalar prefix, scanner skips complete 16-byte lowercase ASCII or
  space blocks when those bytes belong to the same scanner alternative.
  Mixed blocks return to scalar handling. Window stitching reads one byte
  per token from a length index (one additional byte per ordinary ID).
* Decode UTF-8 one scalar at a time. On long letter runs, skip complete
  U+4E00–U+9FFF ideographs by prefix. Tests check every class in this
  range against Unicode tables.
* In ordinary segments of at least 8 KiB, remember up to 128 vocabulary
  misses for pieces of 4–128 bytes, including ASCII identifiers. Allocate
  cache only on first eligible miss. Check every byte before reuse.
  Encoding copies IDs by index from earlier output, even after relocation.
  Counting uses only counts. No cache survives a segment or a call.
* For pieces of at least 8 KiB, test for periods up to 64 bytes. Verify
  every byte against its shifted counterpart, including partial repeats.
  Encode a bounded sample, then look for identical token IDs at ends one
  stride apart. Each overlapping copy shares that same stitch point.
  Copy the intervening IDs in bulk or add their count without expanding
  the output. Without a verified period and stitch, use normal windows.
  Forced fallback tests bypass this shortcut.

### Repeated text

[Serial comparison](../bench/results/repeat-results.txt) uses the nine inputs in `long_runs`,
1.678 MiB combined. Compared with the Blood executable saved immediately
before this change, encoding rose from 283.2 to 929.1 MiB/s for r50k and
from 341.1 to 957.3 MiB/s for p50k. These results apply to repeated text,
not arbitrary documents. Use filter `long_runs` with the command below.
The baseline includes single-document support, but neither build uses
parallel workers for these measurements.

### Scanner selection and ASCII digit groups

[Serial results and repeats](../bench/results/segment-results.txt) compare owned Blood with
`ef44a75` on Apple M5 Pro. These results include window reuse and compact
fallback described below. Both builds used identical MAGI4 tables.

Each ordinary segment selects its scanner once. r50k and p50k share one
loop for runs with and without leading spaces. After a three-byte numeric
token, o200k and cl100k check 16 ASCII digits at once. They process up to
five complete triples per check, leaving incomplete groups and Unicode
neighbors to normal scanning. Every triple still needs a vocabulary hit.

| Serial encoding, MiB/s | Previous Blood | New Blood | Rust |
|---|---:|---:|---:|
| p50k source, 48-byte chunks | 162.1 | 169.1 | 132.6 |
| p50k source, full input | 250.1 | 269.0 | 191.4 |
| o200k random CJK | 214.7 | 296.6 | 165.8 |
| o200k long unrepeated | 58.5 | 63.1 | 48.3 |
| o200k long runs, synthetic | 1831.1 | 2504.1 | 631.8 |
| cl100k long runs, synthetic | 1923.4 | 2490.9 | 659.4 |

Encoding improved on 39 of 42 rows, including all 12 source rows. The
p50k short-chunk gain held on both repeats. Counting improved on 28 rows.
Full-source o200k counting fell from 240.9 to 230.7 MiB/s and remained
slower on repeat. Both operations beat Rust and tiktoken-rs on all 42
timed rows and bpe-openai on all 18 comparable rows in this run. Owned
and mapped modes passed all 72 available verification cases. Private
workloads were unavailable.

### Window reuse and smaller fallback buffers (before scanner changes)

[Release comparisons](../bench/results/window-results.txt) against `ef44a75` on Apple M5 Pro.
Serial encoding in MiB/s, owned tables, identical prepared files:

| Input | Previous Blood | New Blood | Rust |
|---|---:|---:|---:|
| o200k random CJK | 213.6 | 299.4 | 166.5 |
| cl100k random CJK | 97.3 | 110.4 | 74.4 |
| r50k long unrepeated | 57.4 | 65.1 | 49.4 |
| p50k long unrepeated | 57.3 | 64.8 | 49.0 |
| p50k source, 48-byte chunks | 165.4 | 156.8 | 132.2 |

Encoding improved on 29 of 42 timed rows, counting on 21. The p50k
short-chunk slowdown persisted on repeat (163.7 → 158.9 MiB/s).
Blood beat Rust and tiktoken-rs on all 42 rows and bpe-openai on all 18
comparable rows for both operations. Private workloads were unavailable.

Window buffers now serve multiple pieces within one ordinary segment.
Cache offsets reset between pieces. Encoding uses the output vector
directly. Counting keeps a bounded buffer of IDs. Both paths walk token
lengths only in the overlap and still require identical ID and byte end
at each join. A failed pass rolls back only the current piece.

Whole-piece fallback uses about 7 scratch bytes per input byte, down
from 9. Each 32-bit edge key holds rank, position within a 16-byte block,
previous token length and two high ID bits. The remaining 16 ID bits
use a separate array. Tree nodes cache rank and absolute position when
both fit in 64 bits. Larger inputs retain full-width positions.

For 4 MiB of random `a` and `b`, normal encoding took 100.5 → 96.4 ms
and peak process memory fell from 27.45 to 27.28 MiB. With fallback
forced, encoding took 357.6 → 133.6 ms and peak memory fell from 63.14
to 55.16 MiB. Medians of five fresh processes per build and mode.

### Direct index reads and faster pair lookups

[Release results and repeats](../bench/results/index-results.txt), Apple M5 Pro, macOS arm64.
Compared with `09570a2`, mapped o200k open plus first count fell from 0.322
to 0.168 ms. Peak resident memory fell from 3.50 to 2.59 MiB. Owned mode
took 1.996 ms and 17.67 MiB. Rust with built-in tables took 0.023 ms and
2.44 MiB. Medians of 11 fresh processes per mode, 13 tokens, excluding
process launch. Filesystem cache was not flushed.

The scanner now inlines character runs. Pair lookup checks for empty and
terminal slots in one step after a miss. Both Blood builds used identical
mapped tables. Serial encoding throughput in MiB/s, excluding startup:

| Input | Previous Blood | New Blood | Rust |
|---|---:|---:|---:|
| o200k source | 222.3 | 233.5 | 219.9 |
| cl100k source | 234.9 | 243.7 | 231.7 |
| r50k source | 215.8 | 247.8 | 212.6 |
| p50k source | 220.2 | 245.5 | 190.2 |
| o200k varied multilingual | 50.1 | 56.8 | 44.4 |
| o200k random CJK | 172.2 | 214.8 | 165.9 |
| r50k long unrepeated | 49.3 | 53.8 | 49.7 |

Source rows use `source_1MiB` with `src:bench/src` (0.208 MiB available).
In separate runs, both mapped and owned Blood beat Rust and tiktoken-rs
on all 42 timed rows for count and encode, and bpe-openai on all 18
comparable rows. Against the previous build in the same mode, owned Blood
improved on 42 of 42 rows and mapped Blood on 38 of 42 for each operation.
Mapped results on repetitive
inputs varied: o200k multilingual count fell 14% in the full run but only
2% on repeat. r50k long-run encoding rose 8% then fell 8% on repeat.
Both owned and mapped modes passed all 72 available verification cases.
Private fixture and session workloads were unavailable.

### Mapped startup and random CJK

[Release measurements](../bench/results/mapped-results.txt) on Apple M5 Pro. Medians from
nine fresh processes, warm filesystem cache, o200k open plus first count.
Peak resident memory covers this small input, not a fully active vocabulary.

| Mode | First count (ms) | Peak resident MiB |
|---|---:|---:|
| Before changes, owned | 2.016 | 17.22 |
| Current, owned | 2.167 | 17.67 |
| Mapped, original MAGI4 | 0.554 | 5.09 |
| Mapped, MAGI4 with prepared indices | 0.349 | 3.52 |
| Rust, built-in tables | 0.022 | 2.44 |

Window cache now samples both ends, then checks every byte on a candidate
hit. For runs of three-byte scalars, a single four-byte load checks the
current scalar and next lead. The same neighbor ranks still govern merges.
On random o200k CJK, serial encoding rose from 134.6 to 179.6 MiB/s in
mapped mode versus 167.0 MiB/s in Rust. The owned control rose from 134.0
to 173.3 MiB/s. Results varied by workload: mapped r50k and p50k source
encoding fell from 235.2 to 220.7 and 238.5 to 221.4 MiB/s respectively.
No private fixture or session data available.

### Startup and low-reuse text

[Release results](../bench/results/startup-prefix-results.txt) compare serial Blood against
`421c779` on Apple M5 Pro. Median o200k open plus first count fell from
2.348 to 2.120 ms across 11 fresh processes. Rust took 0.023 ms with
in tables. This historical Blood build read prepared files at startup. Loading
checks eight offset differences together and uses scalar checks for
short tokens, invalid offsets, remaining entries and non-native byte order.

MAGI4 uses spare bits in existing tables. During pair insertion, each
occupied slot passed by a collision loses its stop flag. A lookup can
stop on a mismatch at any slot that retains this flag. For three-byte
scalars that cannot start as complete tokens, preparation also checks
whether the first two bytes can merge before either neighbor intervenes.
Fallback still starts from individual bytes.

Serial encoding, MiB/s (before → after):

| Input | o200k | cl100k | r50k | p50k |
|---|---:|---:|---:|---:|
| Varied synthetic words, repeat | 44.2 → 50.7 | 51.8 → 63.4 | 64.4 → 74.0 | 66.5 → 75.6 |
| Random CJK, one long piece | 129.3 → 133.7 | 66.9 → 82.9 | 76.1 → 80.3 | 74.7 → 81.6 |

Varied row uses repeat run after unusually low cl100k throughput. Report
retains both runs. Source results varied: cl100k 256-byte chunks fell
from 202.4 to 199.3 MiB/s on repeat. Private inputs unavailable.

### Source code and whole-piece fallback (before window reuse)

[Serial results](../bench/results/source-fallback-results.txt) compare against saved
multilingual build below. Source input: 0.206 MiB from `src:bench/src`.
Separate ASCII and Unicode checks in letter and punctuation runs, plus
reuse of identifier merges, improved full-document encoding:

| Encoding | Before MiB/s | After MiB/s | Rust MiB/s |
|---|---:|---:|---:|
| o200k | 205.8 | 220.9 | 217.6 |
| cl100k | 207.1 | 226.2 | 225.7 |
| r50k | 185.7 | 233.7 | 216.2 |
| p50k | 169.1 | 233.2 | 199.7 |

Small chunks bypass cache. Encoding 48-byte chunks slowed by 4% on o200k
but improved on other vocabularies. Report includes separate comparisons
against `566f5a3` and repeat measurements after variable system load.

Whole-piece fallback uses 16-position blocks. SIMD finds leftmost minimum
rank in each block. Tournament compares block winners by rank, then absolute
byte position. Each 32-bit token slot stores 18-bit ID and distance to
previous token. Token lengths give forward distances. Scratch storage:
4 bytes per input byte plus 80 bytes per block, about 9 bytes per input
byte instead of 32. This excludes input, output and allocator overhead.

For 4 MiB of random `a` and `b` with forced fallback, median encode time
fell from 995 to 361 ms. Peak resident memory fell from 154.66 to 62.70 MiB.
Normal window processing does not need this whole-piece allocation.

### Multilingual text, CJK and startup (before source and fallback work)

[Serial results](../bench/results/multilingual-results.txt) compare Blood with commit
`566f5a3`, Rust and both references on Apple M5 Pro. Across 42 timed
rows, median Blood/Rust ratios were 1.03× for count and 1.02× for encode.
Blood encoded faster on 22 rows. Source code slowed down on several rows:
cl100k single-document source encoding fell from 225.7 to 211.3 MiB/s
on repeat. No clear overall winner.

Serial encoding, MiB/s (before → after):

| Input | o200k | cl100k | r50k | p50k |
|---|---:|---:|---:|---:|
| Five lines repeated 800 times | 109.6 → 287.0 | 123.1 → 232.5 | 131.2 → 200.3 | 129.5 → 202.4 |
| Varied synthetic words | 44.1 → 44.8 | 55.1 → 53.9 | 66.3 → 63.6 | 66.1 → 66.3 |
| Random CJK, one long piece | 119.5 → 129.5 | 64.3 → 66.5 | 69.6 → 75.5 | 69.4 → 75.9 |

First two rows use repeat run of `bench multilingual` after unusually low
o200k baseline in full run. Report retains both runs. Varied workload uses
deterministic Chinese, Greek, Cyrillic, Arabic and Devanagari sequences.
It tests low reuse, not natural prose. Random CJK row uses unfiltered run.

Blood now keeps prepared MAGI3 bytes in one buffer instead of copying each
section. Regenerated tables matched baseline byte for byte. Across seven
fresh processes, median o200k open plus first count fell from 3.52 to
2.29 ms. Median peak resident memory fell from 31.63 to 17.23 MiB.
Rust took 0.022 ms and used 2.41 MiB for this small input. These probes
exclude process launch time and do not flush filesystem caches. They do
not measure memory after every table page has been read.

Use commands below with baseline executable from `566f5a3`. Use same current
benchmark driver for both builds. Private fixtures unavailable for this run.

## Compare performance (original SIMD milestone, b5d1195)

From repository root after build and preparation:

```sh
MAGI_TOKENIZER_SOURCE=rust/src:bench/src MAGI_TOKENIZER_BLOOD=blood \
  cargo run --release --manifest-path bench/Cargo.toml -- bench
blood/tokenizer startup blood/tables
/usr/bin/time -l blood/tokenizer memory blood/tables 1 count window
```

For side-by-side Blood builds, also set `MAGI_TOKENIZER_BLOOD_BASELINE` to
the earlier executable path. Prepare its matching tables in a `tables`
directory next to that executable, separate from current tables. This
optional executable receives the same data and runs first. Only use
trusted executables. Binaries and generated tables are not tracked.

Append a filter such as `o200k/long_runs` to `bench` for a focused run. Omit
`MAGI_TOKENIZER_BLOOD` for Rust-only comparisons. Set it only to a trusted
build directory: benchmark sends selected inputs and reference results to
that executable on stdin. It does not write corpus files. Memory probe accepts
`count|encode` and `window|fallback`. Use `/usr/bin/time -l` on macOS for
peak resident memory. Rust omits table directory argument.

[Measured results](../bench/results/bench-results.txt) use release builds on Apple M5 Pro,
macOS 27.0.1 arm64, Blood 0.0.19, rustc 1.99.1, tiktoken-rs 0.12.0 and
bpe-openai 0.3.2. Each value shows input MiB/s, higher is faster. Source
workload names specify size limits, not actual sizes. Read MiB column for
actual bytes. No optional fixture or session data supplied. This is not a
release certification.

| Comparison | Shared rows | Blood count | Blood encode |
|---|---:|---:|---:|
| Original Blood port (MAGI2) | 38 | 1.71× | 1.65× |
| Rust magi-tokenizer | 38 | 1.03× | 0.99× |
| tiktoken-rs | 38 | 15.18× | 13.20× |
| bpe-openai | 16 | 3.65× | 3.90× |

Each ratio is the median of Blood throughput divided by peer throughput
per row, from displayed numbers. Optimized Blood encoded faster than original
Blood on 35 of 38 rows and faster than Rust on 17. These runs used separate
timing blocks. Loads varied enough to reverse some results. On focused reruns,
the two source encoders were close on o200k (178.9 MiB/s Blood, 182.2 Rust).
Only the random o200k CJK slowdown persisted among the three regressions
against original Blood. See end of results file for repeats, excluded from
summary ratios. Do not infer a general winner from small differences.

Rust constructs identical inputs for all participants. Blood checks IDs against
tiktoken-rs, piece lengths against Rust, counts against ID lengths, and decoded
text against input. Special workload also checks allow-lists, strict errors and
all Harmony spellings. Unicode sweep and forced fallback run without timing.
Both timers report median of five samples of at least 150 ms, alternating
operation order. Blood measures in its own process, separately from Rust.
Startup, table loading, input transfer and validation stay outside throughput
timers. `startup` includes table loading. tiktoken-rs uses encode for count.
Harmony and p50k_edit share ordinary paths with their base encodings and only
time special handling. Final speedup columns refer to Rust, not Blood.
