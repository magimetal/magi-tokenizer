# Changelog

Notable changes to magi-tokenizer. Versions are published on [crates.io](https://crates.io/crates/magi-tokenizer).
0.0.x releases have no compatibility promise: pin an exact version. From 0.1.0, releases follow the README's
[compatibility policy](README.md#compatibility), and breaking changes are listed under "Breaking".

## [Unreleased]

## [0.1.2] - 2026-12-28

- Document ordinary `o200k_base` as a local text estimate for `gpt-6.2-sol`,
  `gpt-6.2-astra` and `gpt-6.3-astra`. The [evidence](https://github.com/magimetal/magi-tokenizer/blob/d9d4b19/docs/gpt-6-estimates.md)
  covers the GPT-6.x tokenizer, not a specific server route.
- Check exact IDs, counts and decoded bytes on eight synthetic inputs against
  OpenAI's tokenizer worker and Python tiktoken 0.14.0 ([#34](https://github.com/magimetal/magi-tokenizer/issues/34)).
- No changes to runtime behavior, vocabulary, API or dependencies.

### Release verification

Release commit [2639b56](https://github.com/magimetal/magi-tokenizer/commit/2639b568feac4fc8a46ac62d315b0c5e5d5a79a9)
passed both CI workflows and all 84 checks in the unfiltered release benchmark
with `MAGI_TOKENIZER_ASSETS` set, including `fixture_200k` and `session_snapshots`
for all six encodings. A fresh consumer installed 0.1.2 from crates.io and passed
all eight ordinary vectors with default features.

## [0.1.1] - 2026-12-24

Compatible with 0.1.0. Rust 1.88, vocabulary data and Unicode 16 remain unchanged.

Release commit [7dd70ef](https://github.com/magimetal/magi-tokenizer/commit/7dd70ef398b0be50f8dbd526b7c4b07ee8020a56)
passed all 84 checks in the full, unfiltered `bench` run with `MAGI_TOKENIZER_ASSETS` set.
The run included `fixture_200k` and `session_snapshots` for all six encodings.
Both CI workflows passed.

### Added

- All encoding modules now expose `encode_ordinary_batch` and `count_ordinary_batch`
  for independent documents, and `encode_ordinary_parallel` and `count_ordinary_parallel`
  for one document. Serial APIs remain single-threaded.

### Changed

- Skip blocks of ASCII spaces and merge three- and four-byte vocabulary misses
  directly, without initializing merge arrays.
- Stop unsuccessful merge-pair lookups at the last possible slot. The marker
  uses one spare bit per slot and does not increase table size.
- Reuse verified short merges and periodic token cycles. Scan complete ASCII
  blocks and CJK runs and compute window positions inside overlaps only.
- Whole-piece fallback now uses about seven scratch bytes per input byte plus
  block padding, instead of 20 or 32. The older memory figures below describe
  earlier changes.
- The crate now lives in `rust/`. Update local path dependencies to point there.
  The crate name, Cargo features and library API stay the same.
- `encode`, `count`, `encode_allowing_special` and `count_allowing_special` resolve the allow-list once per call,
  and `encode`/`count` no longer re-scan it when checking specials. Special-dense `o200k_harmony` text with every
  name allowed: `count` 55.9 → 8.2 ms and `count_allowing_special` 28.2 → 5.0 ms on 1.2 MB.
- Long pieces (over 128 bytes) reuse window buffers across one call: 4,000 pieces of 129 to 192 bytes made 31,510
  allocations, now 92.
- Encoding reserves one token per 3 bytes instead of 4, so source-like text (0.28 tokens per byte) no longer
  regrows the token list.
- README documents allow-list and long-piece measurements, memory limits and
  fallback behavior. API docs now describe errors for `encode` and `count`.
- `.gitignore` excludes `/.bench-assets/`, a local home for the private benchmark inputs.

## [0.1.0] - 2026-10-24

First release under the README's [compatibility policy](README.md#compatibility). Release check: the full,
unfiltered `bench` passed on `7e90235` and again on the 0.1.0 tree (Rust 1.98.1, Apple M5 Pro) with
`MAGI_TOKENIZER_ASSETS` set, listing `fixture_200k` and `session_snapshots` rows for every encoding. The release
commit changes only the version and documentation. CI passed on `7e90235`.

### Added

- `r50k_base`, `p50k_base` and `p50k_edit` encodings ([#19](https://github.com/magimetal/magi-tokenizer/issues/19)):
  modules `magi_tokenizer::r50k_base` (feature `r50k_base`), `magi_tokenizer::p50k_base` and
  `magi_tokenizer::p50k_edit` (both feature `p50k_base`, sharing one set of tables), with the same functions as the
  other encodings. A third hand-written scanner covers their shared split pattern (case-sensitive contractions,
  ` ?` prefixed runs of any length, `\s++$`). `build.rs` now accepts declared missing ranks, for `p50k_base`'s hole at
  50256 (`<|endoftext|>`); `token_bytes` and `decode` return the special token there. Special tokens:
  `END_OF_TEXT` = 50256 in all three; `p50k_edit` adds `FIM_PREFIX`/`FIM_MIDDLE`/`FIM_SUFFIX` = 50281–50283.
- `bench` checks `r50k_base`, `p50k_base` and `p50k_edit` exact IDs, counts, decoding, allow-lists and
  disallowed-special errors against tiktoken-rs 0.12.0 on every workload, `unicode_sweep` and `forced_fallback`
  included. bpe-openai has none of them, so `r50k`/`p50k` are timed against tiktoken-rs only, and `p50k_edit`'s
  ordinary workloads are checked, not timed. Measured (ARM64 macOS, this repository's source): `r50k` count 289 MiB/s
  on 1 MiB of source (17.8× tiktoken-rs), 1,171 MiB/s on long runs (50×); `p50k` 281 MiB/s (17.9×) and 1,157 MiB/s
  (73×).
- Costs ([#19](https://github.com/magimetal/magi-tokenizer/issues/19)), stripped fat-LTO program counting one
  string, Apple M5 Pro: calling `r50k_base` or `p50k_base` adds 5.3 MB (20.1 → 25.4 MB), both 10.4 MB; enabling a
  feature without calling it adds nothing. Clean release build 3.3 s → 3.8 s with one feature enabled, 3.9 s with
  one called, 4.6 s with both called (median of three). `o200k_base` and `cl100k_base` throughput is unchanged
  within noise in interleaved runs against `e4543bc` on one fixed corpus (cl100k source count
  307/294/257 → 306/291/256 MiB/s for 1 MiB/256 B/48 B chunks, four rounds each).
- `o200k_harmony` encoding (`gpt-oss-*`) ([#18](https://github.com/magimetal/magi-tokenizer/issues/18)): module
  `magi_tokenizer::o200k_harmony` with the same functions as the other encodings. It reuses `o200k_base`'s scanner
  and tables, so ordinary IDs are identical; its 1,090 special tokens (IDs 199,998–201,087, named tokens plus
  `<|reserved_{id}|>`) match tiktoken-rs 0.12.0. Named-token constants: `START_OF_TEXT`, `END_OF_TEXT`, `RETURN`,
  `CONSTRAIN`, `CHANNEL`, `START`, `END`, `MESSAGE`, `CALL`. Cost: 49,552 bytes in a stripped LTO release binary
  that calls it (ARM64 macOS).
- `bench` checks `o200k_harmony` exact IDs, counts, decoding, allow-lists and disallowed-special errors against
  tiktoken-rs on every workload. bpe-openai has no Harmony tokenizer, so Harmony's ordinary workloads are checked,
  not timed. A new `special_tokens` workload times special-token encoding against tiktoken-rs for all encodings.
- Special-token allow-lists and error mode for both encodings
  ([#10](https://github.com/magimetal/magi-tokenizer/issues/10)): `encode_allowing_special` and
  `count_allowing_special` match tiktoken-rs 0.12.0 `CoreBPE::encode(text, allowed_special)`. `encode` and `count`
  follow Python tiktoken's default `encode()`: special-token text not in the allow-list returns
  `Err(DisallowedSpecialToken)` with the leftmost token and its byte offset. `bench` checks both against the
  references before timing.
- `cl100k_base` encoding behind the `cl100k_base` feature ([#8](https://github.com/magimetal/magi-tokenizer/issues/8)):
  module `magi_tokenizer::cl100k_base` with the same functions and constants as `o200k_base`, a second hand-written
  scanner for its regex, and its own build-time tables. Programs that call it grow by about 10 MB (fat-LTO release,
  ARM64 macOS: 20.1 → 30.2 MB); enabling the feature without calling it does not change size. Clean release builds
  of a one-call program took 3.6 s without the feature and 4.5 s with it.
- Module `magi_tokenizer::o200k_base`; the crate root still re-exports it, so existing code is unchanged.
- `bench` checks exact token IDs, counts, special tokens and decoding against tiktoken-rs for both encodings before
  timing, including a Unicode sweep, scanner edge cases and forced whole-piece fallback.

### Changed

- Special-token lookup takes the text from `<|` to the next `|>` as the only candidate and binary-searches it for
  long lists (`o200k_harmony`), instead of comparing every token at each `<|`. `token_bytes` finds special IDs by
  binary search. Compile-time assertions check that each `SPECIAL_TOKENS` list is sorted by ID and that every
  token is `<|`…`|>` with no inner `|>`. Short lists (`o200k_base`, `cl100k_base`) keep the direct comparison.
  Old and new builds run alternately on one fixed corpus (ARM64 macOS, background load): ordinary throughput is
  unchanged within noise (cl100k source count 295/241/285 → 300/253/288 MiB/s for 1 MiB/48 B/256 B chunks). The new
  `special_tokens` workload measured o200k 271 → 268 MiB/s and cl100k 274 → 271 MiB/s (median of 3), about 1% lower
  and within the 27 MiB/s spread between runs. `o200k_harmony` special-token encoding runs at about 240 MiB/s,
  about 10× tiktoken-rs.
- README benchmark tables refreshed from the 0.1.0 release run, now covering every encoding and workload, and
  startup re-measured (first count 0.014 ms, tiktoken-rs 37 ms, bpe-openai 23 ms). Quick start uses
  `magi-tokenizer = "0.1"`.
- README documents the compatibility policy ([#13](https://github.com/magimetal/magi-tokenizer/issues/13)),
  starting with 0.1.0. Within a minor version, token IDs stay equal to tiktoken-rs 0.12.0 with Unicode 16 data,
  public items of the crate root, `o200k_base` and `cl100k_base` and the `cl100k_base` feature are kept, and the
  minimum Rust version stays 1.88. Breaking any of these needs a new minor version; reference mismatches are fixed
  as bugs in patch releases. `harness`, speed, memory, binary size and build time are not covered. GitHub releases
  repeat the changelog section.
- The magi-code pilot plan moved to `docs/archive/magi-code-pilot.md` and is no longer maintained. Remaining gaps are
  tracked in issues #8–#17. The README published with 0.0.2 still links to the old path.
- Added this changelog, backfilled from git history.
- Whole-piece fallback has a fixed memory bound ([#12](https://github.com/magimetal/magi-tokenizer/issues/12)): a
  tournament tree replaces the binary heap, so the merge allocates exactly 20 bytes of working memory per piece byte
  (32 at 4 GiB and above), once, in O(n log n) time. Peak RSS on a forced 64 MiB fallback fell from 1,750 MB to
  1,414 MB and time from 13.6 s to 11.8 s; window timings are unchanged. Token IDs are unchanged: `bench` exact-ID
  checks pass for both encodings, including `forced_fallback`. There is still no memory-limit setting.
- Release step for private inputs ([#17](https://github.com/magimetal/magi-tokenizer/issues/17)): README
  "Releasing" requires a full, unfiltered `bench` run with `MAGI_TOKENIZER_ASSETS` set before each publish, since CI
  cannot check `fixture_200k` or `session_snapshots`. `bench` now prints a notice to stderr when it skips them.
- Short-piece speedups for both encodings ([#8](https://github.com/magimetal/magi-tokenizer/issues/8)): one- and
  two-byte pieces skip the vocabulary hash table, merges of pieces under 32 bytes shift parts with a loop instead
  of memmove, and encoding loops scan byte slices. Interleaved runs against `824a427` on one ARM64 macOS machine
  measured +0.5% to +3.2% throughput; token IDs are unchanged.
- README records the decision that model-name routing stays with applications
  ([#9](https://github.com/magimetal/magi-tokenizer/issues/9)), with reasons and guidance for unknown model names.
  The Scope table now lists the full upstream tiktoken mapping, including `gpt-oss-*` → `o200k_harmony`.
- README records the decision that encoding takes `&str` only ([#11](https://github.com/magimetal/magi-tokenizer/issues/11)):
  no reference defines tokens for invalid UTF-8 in a public API. Callers convert bytes with `String::from_utf8_lossy`,
  which replaces invalid sequences as Python's `errors="replace"` does.
- More CJK characters start merging as one part ([#14](https://github.com/magimetal/magi-tokenizer/issues/14)):
  tokens that join only a character's last byte to the next character are checked at runtime against the actual
  next byte, with a new 4,096-entry table per encoding, instead of at build time against every possible neighbour.
  Eligible single-token CJK characters (U+4E00–U+9FFF) rose from 1,037 to 2,493 of 2,515 in `o200k_base` and from
  432 to 546 of 549 in `cl100k_base`. New `bench` workload `random_cjk_ineligible` (240 KB of random CJK, none
  eligible before) went from 59.9 to 240.5 MiB/s count in `o200k_base` (2.68× bpe-openai, was 0.65×) and from 55.8
  to 115.7 MiB/s in `cl100k_base` (1.34×, was 0.64×). `o200k_base` `long_unrepeated`, which includes random CJK, rose
  from 68.6 to 76.0 MiB/s; other workloads stayed within run-to-run variation. Token IDs
  are unchanged: `bench` exact-ID checks pass for both encodings, including `unicode_sweep` and `forced_fallback`.

### Removed

- Differential verification and file-check commands, their test-only hooks and direct dependencies, and CI test runs.
  Throughput, startup and memory benchmarks remain; CI retains build and clippy coverage.

## [0.0.2] - 2026-10-23

### Changed

- Faster merging for long pieces of 2- and 3-byte characters ([#6](https://github.com/magimetal/magi-tokenizer/issues/6)).
  Merging starts an eligible character as one part instead of separate bytes. `build.rs` marks a character eligible
  only when the result is identical, so token IDs do not change. Adds a 256 KiB embedded table.
  Probe, ms per 240 KB call (0.0.1 → 0.0.2, bpe-openai): random CJK from 8 characters 4.2 → 2.1 (2.4); random
  Hangul 4.4 → 1.3 (2.4); random CJK from mostly ineligible characters 4.5 → 2.7 (2.6).
  `bench`: `multilingual` count 137 → 178 MiB/s, `long_unrepeated` 58 → 69 MiB/s.
- README: random CJK section and known limitations updated to match.

## [0.0.1] - 2026-10-17

First release. Published from commit `23c0680` with the version set to 0.0.1 locally; the repository still said
0.1.0 until 0.0.2.

### Added

- Exact `o200k_base` tokenizer, matching tiktoken's `encode_ordinary` and `encode(text, allowed_special="all")`:
  `encode_ordinary`, `encode_ordinary_into`, `encode_with_special_tokens`, `count_ordinary`,
  `count_with_special_tokens`, `decode`, `decode_bytes`, `token_bytes`, `pieces`, and the `END_OF_TEXT`,
  `END_OF_PROMPT`, `SPECIAL_TOKENS` and `ORDINARY_TOKEN_COUNT` constants.
- Vocabulary and merge tables built at compile time by `build.rs` and embedded in the target's byte order: no
  vocabulary loading at run time.
- Hand-written pretokenizer for the o200k regex, with Unicode 16 classes generated by `tools/gen-unicode`.
- Short pieces merged in fixed stack arrays without allocation. Long pieces merged in overlapping, cached windows,
  with bounded memory when counting, and an exact whole-piece heap fallback.
- `magi-tokenizer-bench`: differential `verify` against tiktoken-rs, `bench` against tiktoken-rs and bpe-openai,
  `startup`, `memory` and `check` commands.
- Fallback forced and measured in `verify`; differential tests of each merge path
  ([#1](https://github.com/magimetal/magi-tokenizer/issues/1), [#2](https://github.com/magimetal/magi-tokenizer/issues/2)).
- Panic audit: compile-time index invariants and a documented panic guarantee
  ([#3](https://github.com/magimetal/magi-tokenizer/issues/3)).
- CI: builds on Rust 1.88 (MSRV) and 1.90; clippy and `verify` on x86_64 and ARM64 Linux, ARM64 macOS, x86_64 and
  ARM64 Windows, i686 Linux and big-endian s390x Linux under QEMU ([#4](https://github.com/magimetal/magi-tokenizer/issues/4)).
- Licensing: license expression `Apache-2.0 AND MIT AND Unicode-3.0`, full Unicode License v3 in `NOTICE`
  ([#5](https://github.com/magimetal/magi-tokenizer/issues/5)).

[Unreleased]: https://github.com/magimetal/magi-tokenizer/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/magimetal/magi-tokenizer/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/magimetal/magi-tokenizer/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/magimetal/magi-tokenizer/compare/v0.0.2...v0.1.0
[0.0.2]: https://github.com/magimetal/magi-tokenizer/compare/23c0680...v0.0.2
[0.0.1]: https://github.com/magimetal/magi-tokenizer/tree/23c0680
