# Blood changelog

## 0.2.3 · 2027-01-01

- Updated the workspace from Blood 0.0.27 to 0.0.30 ([#45](https://github.com/magimetal/magi-tokenizer/issues/45)). Use Blood 0.0.30 for this release. On macOS and Linux arm64, use Apple Clang 17+ or upstream Clang 18+.
- Blood CI now verifies the package and all three table modes on macOS arm64, Linux x86-64, and Linux arm64.
- The tokenizer API, token IDs, vocabulary, and Unicode tables are unchanged.

### Release verification

On macOS 27.0.1 (arm64) with Blood 0.0.30, the unfiltered release benchmark with
assets passed all 84 checks in embedded mode at commit
[28ec791](https://github.com/magimetal/magi-tokenizer/commit/28ec79115d7a10cedf8d4fd6a5137905401d544b),
including `fixture_200k` and `session_snapshots` for all six encodings. Only
this changelog changed after that commit.

## 0.2.2 · 2026-12-30

- Updated workspace and CI from Blood 0.0.23 to 0.0.27 ([#35](https://github.com/magimetal/magi-tokenizer/issues/35)).
- CI verifies embedded, mapped and owned tables ([#36](https://github.com/magimetal/magi-tokenizer/issues/36)).
- Updated the maintainer CLI and data generator to consume UTF-8 buffers ([#37](https://github.com/magimetal/magi-tokenizer/issues/37)).
- Library behavior, API, vocabulary data and Unicode tables did not change.

### Release verification

Release commit [7657905](https://github.com/magimetal/magi-tokenizer/commit/7657905c4baefb010567926eadf0423a19751fd8)
passed both CI workflows. On macOS 27.0.1 (arm64) with Blood 0.0.27,
check, lint and all 33 uncached release tests passed. Public reference
verification passed all 72 checks in each of the embedded, mapped and owned
modes. The unfiltered release benchmark with assets passed all 84 checks in
embedded mode, including `fixture_200k` and `session_snapshots` for all six
encodings.

Fresh apps installed `blood-v0.2.2` from GitHub on Blood 0.0.27 and 0.0.23.
All locks resolved to the release commit. The six-encoding demo and
`magi.core` coexistence check passed on both versions with frozen locks.

## 0.2.1 · 2026-12-28

- Document ordinary `o200k_base` as a local text estimate for `gpt-6.2-sol`,
  `gpt-6.2-astra` and `gpt-6.3-astra`. The [evidence](https://github.com/magimetal/magi-tokenizer/blob/d9d4b19/docs/gpt-6-estimates.md)
  covers the GPT-6.x tokenizer, not a specific server route.
- Check exact IDs, counts and decoded bytes on eight synthetic inputs against
  OpenAI's tokenizer worker and Python tiktoken 0.14.0 ([#34](https://github.com/magimetal/magi-tokenizer/issues/34)).
- Run the same tests in an external app with a frozen Git dependency.
- No changes to runtime behavior, vocabulary, API or dependencies.

### Release verification

Release commit [2639b56](https://github.com/magimetal/magi-tokenizer/commit/2639b568feac4fc8a46ac62d315b0c5e5d5a79a9)
passed both CI workflows and all 84 checks in the unfiltered release benchmark
with `MAGI_TOKENIZER_ASSETS` set, including `fixture_200k` and `session_snapshots`
for all six encodings. Fresh apps installed `blood-v0.2.1` from GitHub on Blood
0.0.23 and 0.0.22. Both passed the eight vectors, the six-encoding demo and
the `magi.core` coexistence check with frozen locks.

## 0.2.0 · 2026-12-26

- **Breaking:** renamed the package and root namespace from `magi` to
  `magi_tokenizer`. Apps that define their own `magi.*` packages can now
  install the library from Git. Use `--name=magi_tokenizer` and replace
  `magi.Tokenizer.new()?` with `magi_tokenizer.Tokenizer.new()?`.
  No alias for the old name. See [migration](README.md#migrate-from-01x).
- Token IDs, counts, decoding, encodings, method signatures, vocabulary data
  and Unicode tables remain unchanged.
- CI now builds an app that owns `magi.core` and imports the tokenizer from Git.

### Release verification

Full unfiltered benchmark passed all 84 checks on `bab9fafb1ffb8ec37def9616e9f391f4937727d3`
with embedded Blood 0.0.23, including `fixture_200k` and `session_snapshots` for all six encodings.
Both CI workflows passed. Fresh apps on Blood 0.0.23 and 0.0.22 installed `blood-v0.2.0` from GitHub
and ran all six encodings with a frozen dependency lock and no capability grants. An app that owns
`magi.core` also passed on both versions.

## 0.1.1 · 2026-12-25

- Updated workspace and CI from Blood 0.0.19 to 0.0.23.
- Tokenizer API, vocabulary data and Unicode tables remain unchanged.

### Release verification

Full unfiltered benchmark passed all 84 checks on `a833f25da8436ec0293268bd56c7686742742847`
with embedded Blood 0.0.23, including `fixture_200k` and `session_snapshots` for all six encodings.
Both CI workflows passed. A fresh app installed `blood-v0.1.1` from GitHub and ran all six
encodings with a frozen dependency lock and no capability grants.

## 0.1.0 · 2026-12-23

First Git release: `blood-v0.1.0` for Blood 0.0.19.

- Install the native `magi` library from the `blood/` Git subdirectory.
- `Tokenizer.new()?` selects o200k_base. `Tokenizer.for_encoding(encoding)?`
  supports all six encodings without services or external files.
- The CLI now builds separately as `magi_cli.main`. To export optional
  MAGI4 tables, use `tokenizer prepare TABLES` instead of `prepare ROOT TABLES`.
- File loading and parallel calls moved to the optional workspace package
  `magi_host`. Replace `Tokenizer.open` with `magi_host.open` and the directory
  form of `Tokenizer.from_vocabulary` with `magi_host.from_vocabulary`.
  Pass the tokenizer first to parallel and batch functions.
- For in-memory data use `Tokenizer.from_snapshot` (owned) or
  `Tokenizer.from_vocabulary` (borrowed). Both take Unicode bytes directly.

### Release verification

Full unfiltered release benchmark passed on `93597d13d1f6057805b3076561c6ebd4d2ee536f`
with embedded Blood, including `fixture_200k` and `session_snapshots` for all
six encodings (84 encoding/workload combinations). Both GitHub CI workflows passed.
