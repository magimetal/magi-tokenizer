# Maintainer commands

Run from the repository root. Use Blood 0.0.30 for the Blood checks. Consumers do not run generators.

## Build and check

After upgrading an existing checkout to Blood 0.0.30, run `blood load .` once
to rebuild the local store.

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml
cargo clippy --release --locked --manifest-path rust/Cargo.toml --all-features -- -D warnings
cargo clippy --release --locked --manifest-path bench/Cargo.toml -- -D warnings
cargo run --release --locked --manifest-path examples/rust/Cargo.toml

blood check && blood lint
BLOOD_NO_VERDICT_CACHE=1 BLOOD_THREADS=4 blood test --release
blood build demo.main --release -o .blood/demo && .blood/demo
blood build magi_cli.main --release -o blood/tokenizer
```

To check Git installation before pushing, use a clean separate Blood app after
committing changes. Replace `REPO` with the absolute checkout path and `SHA`
with its 40-character commit ID:

```sh
blood pkg add file:///REPO/.git --name=magi_tokenizer --path=blood --rev=SHA
blood check
blood build --release --frozen -o demo
```

`tests/coexistence` is a separate workspace that owns `magi.*`. Copy it outside
the checkout, run the same `blood pkg add` command in its `app` directory, then
run `blood build magi.app.main --release --frozen -o run-app` at its root.

## Generate Blood data

Canonical vocabulary files live in `rust/assets/`. The Unicode 16 data comes
from `rust/src/unicode_classes.rs`. Only regenerate Unicode for an intentional
change, using `cargo run --release --manifest-path tools/gen-unicode/Cargo.toml`.
Do not edit generated files. After changing source data or generator:

```sh
blood build pack.main --release -o .blood/pack
.blood/pack rust blood/generated
blood check && blood test --release
```

Commit generated Blood modules with their inputs. Keep LICENSE and NOTICE
identical in both packages and at repository root. The generator stores
length-prefixed bytes in rank order. p50k skips ID 50256. Table construction
checks rank counts and merge counts. All six encodings ship together.

## Cross-language checks

Build CLI above. On Unix, fix source input and export tables to an unused
directory. Never modify files in use by mapped tokenizers:

```sh
export BLOOD_THREADS=4 MAGI_TOKENIZER_SOURCE=rust/src:bench/src MAGI_TOKENIZER_BLOOD=blood
unset MAGI_TOKENIZER_ASSETS
blood/tokenizer prepare blood/tables
```

CI checks all three table modes with the same CLI and tables. The first run
covers embedded tables, with mapped tables as baseline:

```sh
MAGI_TOKENIZER_BLOOD_EMBEDDED=1 MAGI_TOKENIZER_BLOOD_BASELINE=blood/tokenizer \
  MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED=1 \
  cargo run --release --locked --manifest-path bench/Cargo.toml -- verify
```

The second run covers owned tables, which the CLI reads into memory. Owned is
the default, so unset every mode and baseline variable. The driver tests only
whether a variable is present: even `0` or an empty value turns it on.

```sh
unset MAGI_TOKENIZER_BLOOD_EMBEDDED MAGI_TOKENIZER_BLOOD_MAPPED
unset MAGI_TOKENIZER_BLOOD_BASELINE MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED
cargo run --release --locked --manifest-path bench/Cargo.toml -- verify
```

Each run must end with `Verified 72 encoding/workload combinations without
timing.` That is 12 public cases for each of six encodings. A filtered run
reports a smaller total. CI also counts the cases for each encoding. If you add
or remove a workload, update those counts in `.github/workflows/blood.yml`, and
the total here and in `blood/README.md`.

To time embedded tables, keep those variables unset and set them only for each
command. The commands below use no baseline, an owned baseline and a mapped
baseline:

```sh
MAGI_TOKENIZER_BLOOD_EMBEDDED=1 cargo run --release --locked --manifest-path bench/Cargo.toml -- bench
MAGI_TOKENIZER_BLOOD_EMBEDDED=1 MAGI_TOKENIZER_BLOOD_BASELINE=blood/tokenizer cargo run --release --locked --manifest-path bench/Cargo.toml -- bench
MAGI_TOKENIZER_BLOOD_EMBEDDED=1 MAGI_TOKENIZER_BLOOD_BASELINE=blood/tokenizer MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED=1 cargo run --release --locked --manifest-path bench/Cargo.toml -- bench
```

Use `;` instead of `:` for Windows path lists. Historical results retain paths
from their own commits.

## Releases

Version library manifests and changelogs independently. Use `blood-vX.Y.Z`
for Blood Git tags. Existing Rust release tags stay valid. Run `cargo package
--manifest-path rust/Cargo.toml` before a Rust release. Before publication,
run the unfiltered release benchmark with `MAGI_TOKENIZER_ASSETS` set on the
release commit. Confirm `fixture_200k` and `session_snapshots` for every
encoding. Record commit and outcome in package changelog. Never commit
private inputs. A public-only benchmark is not release certification.
