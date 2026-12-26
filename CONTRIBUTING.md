# Maintainer commands

Run from repository root. Consumers do not run generators.

## Build and check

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

Build CLI above. On Unix, fix source input and choose packaged Blood data:

```sh
export BLOOD_THREADS=4 MAGI_TOKENIZER_SOURCE=rust/src:bench/src
export MAGI_TOKENIZER_BLOOD=blood MAGI_TOKENIZER_BLOOD_EMBEDDED=1
cargo run --release --locked --manifest-path bench/Cargo.toml -- verify
cargo run --release --locked --manifest-path bench/Cargo.toml -- bench
```

Use `;` instead of `:` for Windows path lists. For file-backed comparison,
export to an unused directory with `blood/tokenizer prepare blood/tables`.
Set `MAGI_TOKENIZER_BLOOD_BASELINE=blood/tokenizer` to compare embedded
with owned, or also set `MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED=1` for mapped.
Never modify files in use by mapped tokenizers. Historical results retain
paths from their own commits.

## Releases

Version library manifests and changelogs independently. Use `blood-vX.Y.Z`
for Blood Git tags. Existing Rust release tags stay valid. Run `cargo package
--manifest-path rust/Cargo.toml` before a Rust release. Before publication,
run the unfiltered release benchmark with `MAGI_TOKENIZER_ASSETS` set on the
release commit. Confirm `fixture_200k` and `session_snapshots` for every
encoding. Record commit and outcome in package changelog. Never commit
private inputs. A public-only benchmark is not release certification.
