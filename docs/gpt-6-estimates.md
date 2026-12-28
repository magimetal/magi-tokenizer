# Local token estimates for GPT-6.2 and GPT-6.3

Use `o200k_base` in **ordinary** mode to estimate the UTF-8 text you supply.
Label the result a local estimate. The application still chooses the model,
accounts for request framing and manages the context window.

| Exact model | Local reference | Evidence as of 2026-12-28 | Confirmed route encoding |
| --- | --- | --- | --- |
| `gpt-6.2-sol` | `o200k_base` | GPT-6.x tool only | Unknown |
| `gpt-6.2-astra` | `o200k_base` | GPT-6.x tool only | Unknown |
| `gpt-6.3-astra` | `o200k_base` | GPT-6.x tool only | Unknown |

[OpenAI's tokenizer](https://developers.openai.com/api/docs/tokenizer) selects
`o200k_base` for “GPT-6.x, GPT-5.x, o1, o3”. Its selector does not distinguish
these three models. The [published tiktoken map](https://github.com/openai/tiktoken/blob/79dc2c0533685b893616c78160b5d9e40876e724/tiktoken/model.py)
has no matching name or prefix. Ordinary IDs cannot distinguish
[Harmony from base](https://github.com/openai/tiktoken/blob/79dc2c0533685b893616c78160b5d9e40876e724/tiktoken_ext/openai_public.py#L95-L141):
they share the same ranks and split pattern. Family agreement does not establish a server's
special-token policy or total request count. Don't infer a rule for other model names.

## Count the same text

Blood (propagate `Malformed` and reuse `m`):

```blood
let m = magi_tokenizer.Tokenizer.for_encoding(.O200kBase)?
let count = m.count_ordinary(text)
let ids = m.encode_ordinary(text)
let bytes = m.decode_bytes(ids)
```

Rust (no features required):

```rust
use magi_tokenizer::o200k_base;
let count = o200k_base::count_ordinary(text);
let ids = o200k_base::encode_ordinary(text);
let bytes = o200k_base::decode_bytes(&ids);
```

For a count alone, skip encoding and decoding. Ordinary mode treats strings
such as `<|endoftext|>` literally, even inside code or JSON.

## Evidence and reproduction

The [Rust](../rust/tests/ordinary.rs) and [Blood](../examples/blood/main_tests.blood)
tests contain the exact inputs and expected IDs. Both matched every ID, count and
decoded byte. The first case reproduces [#34](https://github.com/magimetal/magi-tokenizer/issues/34)
(two LF separators, no final newline). Each case gives different IDs under `cl100k_base`.

| Input, in test order | Ordinary tokens |
| --- | ---: |
| Code, Japanese, emoji and JSON from #34 | 32 |
| Operators and five-digit number | 16 |
| JSON with literal escapes | 17 |
| Tabs, spaces, CRLF twice and trailing spaces | 5 |
| Mixed CJK | 8 |
| Composed é and e + U+0301 | 4 |
| Skin tone, zero-width joiner and flag | 11 |
| Two literal special-token spellings | 14 |

We obtained all eight reference sequences with [Python tiktoken 0.14.0](https://github.com/openai/tiktoken/tree/4e71bbe0c078468e00fefbf94b39849389f346e5)
and compared them with the public tokenizer's worker locally, without sending
text to a provider. The worker takes the original string, avoiding browser
textarea conversion of CRLF to LF. Assets under `https://developers.openai.com/_astro/`
on 2026-12-28:

- Selector: `Tokenizer.react.VdmFuvfJ.js`
- Worker: `Tokenizer.worker.react-Dv3wdugL.js`
- Ranks and pattern: `o200k_base-DufpEp7C.js`

Run from the checkout with no reference packages or network:

```sh
cargo test --offline --locked --manifest-path rust/Cargo.toml --test ordinary
blood test --release examples/blood/main_tests.blood
```

CI also runs the Blood test in a fresh app with a frozen local Git dependency.

### Refresh the evidence

1. Check the exact names and prefixes in the latest upstream map. Record the
   revision and date. Only promote a route to confirmed with an authoritative
   mapping that covers that model and route.
2. Check the family selector and record the new asset names. Compare **Token IDs**
   for each synthetic input. For byte-sensitive inputs pass `{encoding: "o200k_base", input: text}`
   to the worker and read `ids` and `total`. Preserve escapes and Unicode normalization.
3. Independently compare `tiktoken.get_encoding("o200k_base").encode_ordinary(text)`.
   Verify the [vocabulary](../rust/assets/o200k_base.tiktoken) SHA-256 against upstream:
   `446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d`.
4. Rerun both suites. If they disagree, report the smallest differing UTF-8
   input, reference revisions and both ID lists before changing any expectation.
