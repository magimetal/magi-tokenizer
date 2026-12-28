// #34: OpenAI GPT-6.x tokenizer worker and Python tiktoken 0.14.0.
// Inputs and provenance: docs/gpt-6-estimates.md.
use magi_tokenizer::o200k_base;

fn check(text: &str, expected: &[u32]) {
    let ids = o200k_base::encode_ordinary(text);
    assert_eq!(ids, expected, "{text:?}");
    assert_eq!(o200k_base::count_ordinary(text), expected.len(), "{text:?}");
    assert_eq!(
        o200k_base::decode_bytes(&ids).as_deref(),
        Some(text.as_bytes()),
        "{text:?}"
    );
}

#[test]
fn o200k_family_vectors() {
    check(
        "fn count(x: u64) -> u64 { x + 42 }\nこんにちは世界 🩸 café\n{\"ok\":true,\"result\":\"λ\"}",
        &[
            13682, 3605, 4061, 25, 337, 2220, 8, 2747, 337, 2220, 354, 1215, 659, 220, 4689, 606,
            95839, 28428, 9552, 102, 116, 30469, 198, 10848, 525, 1243, 3309, 3532, 2521, 7534,
            1727, 18583,
        ],
    );
    check(
        "if (n >= 12345) { return n >> 2; }",
        &[
            366, 350, 77, 5064, 220, 7633, 2548, 8, 354, 622, 297, 6832, 220, 17, 26, 388,
        ],
    );
    check(
        "{\"path\":\"C:\\\\tmp\",\"s\":\"a\\n\\\"b\\u03bb\"}",
        &[
            10848, 4189, 7534, 34, 47754, 11669, 4294, 82, 7534, 64, 3392, 4017, 65, 7570, 3659,
            10029, 18583,
        ],
    );
    check(" \t  a  \r\n\r\n\tb   ", &[160432, 261, 162199, 3722, 271]);
    check(
        "東京で中文を読む。한글",
        &[108713, 4344, 10667, 7277, 75712, 788, 3748, 20442],
    );
    check("café cafe\u{301}", &[66, 103112, 50672, 13430]);
    check(
        "👩🏽\u{200d}💻🇯🇵",
        &[
            28823, 102, 52622, 121, 2524, 31446, 119, 55506, 107, 55506, 113,
        ],
    );
    check(
        "<|endoftext|> <|endofprompt|>",
        &[
            27, 91, 419, 1440, 919, 91, 29, 464, 91, 419, 1440, 82467, 91, 29,
        ],
    );
}
