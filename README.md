# magi-tokenizer

Exact BPE tokenization in [Rust](rust/README.md) and [Blood](blood/README.md).
Both libraries run offline with no third-party runtime dependencies. Neither
requires the other language, a separate vocabulary download or a data path.

| Package | Default | Other encodings | Example |
|---|---|---|---|
| [magi-tokenizer](rust/) · Rust 1.88+ | o200k_base | Harmony included, other families behind Cargo features | [Rust](examples/rust/src/main.rs) |
| [magi_tokenizer](blood/) · Blood 0.0.29 | o200k_base | All six included | [Blood](examples/blood/main.blood) |

Supported encodings: `o200k_base`, `o200k_harmony`, `cl100k_base`, `r50k_base`,
`p50k_base` and `p50k_edit`. Choose an encoding explicitly when the default
does not apply. No model-name lookup.

For `gpt-6.2-sol`, `gpt-6.2-astra` and `gpt-6.3-astra`, use ordinary `o200k_base`
for [local text estimates](docs/gpt-6-estimates.md). The GPT-6.x tokenizer
agrees on eight examples. Exact route encodings remain unconfirmed.

## Blood

If your app uses Blood 0.0.29, choose a commit from `main` that includes the
Blood 0.0.29 upgrade. To print the full commit ID at the tip of `main`, run:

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

Keep `package.lock` for reproducible builds. Blood reserves the name `blood`,
so specify `--name=magi_tokenizer`. In a function that propagates `Malformed`:

```blood
let m = magi_tokenizer.Tokenizer.new()?
let ids = m.encode_ordinary("Hello, world!")  // [13225, 11, 2375, 0]
let count = m.count_ordinary("Hello, world!")
let text = m.decode(ids)
```

Reuse `m`. Initialization builds lookup tables for the selected encoding once.
For a different encoding use `magi_tokenizer.Tokenizer.for_encoding(.Cl100kBase)?`.
Blood 0.1.x used the name `magi`. See [migration](blood/README.md#migrate-from-01x).
Blood is pre-alpha. See [upstream safety notes](https://github.com/anomalyco/blood/blob/v0.0.29/.github/SECURITY.md).

## Rust

```sh
cargo add magi-tokenizer
```

```rust
let ids = magi_tokenizer::encode_ordinary("Hello, world!");
assert_eq!(ids, [13225, 11, 2375, 0]);
```

See [Rust features and API](rust/README.md) for other encodings and special-token policies.

## From a checkout

Run only the commands for your language from repository root:

```sh
# Blood: no Rust, generator or external table files needed
blood build demo.main --release -o .blood/demo
.blood/demo
blood test --release

# Rust: no Blood compiler needed
cargo build --release --manifest-path rust/Cargo.toml
cargo run --release --manifest-path examples/rust/Cargo.toml
```

`workspace.blood` connects the Blood library, example and maintainer tools.
Rust library and benchmark have independent Cargo manifests. For shared
verification, see [maintainer commands](CONTRIBUTING.md) and
[benchmark history](bench/results/README.md).

## License

Code: Apache-2.0. OpenAI tiktoken vocabularies: MIT. Unicode data:
Unicode License v3. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
Both packages include these files. Release notes: [Rust](rust/CHANGELOG.md)
and [Blood](blood/CHANGELOG.md).
