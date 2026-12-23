fn main() {
    let text = "Hello, world!";
    let ids = magi_tokenizer::encode_ordinary(text);
    assert_eq!(ids, [13225, 11, 2375, 0]);
    assert_eq!(magi_tokenizer::count_ordinary(text), ids.len());
    assert_eq!(magi_tokenizer::decode(&ids).as_deref(), Some(text));
}
