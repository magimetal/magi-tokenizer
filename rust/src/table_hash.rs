// Hash functions and table geometry shared by `build.rs` (table generation) and the library
// (lookups). Both sides must agree bit-for-bit, so they include this one file. Each encoding's table sizes are
// chosen in `build.rs` and emitted with its tables, so lookups always use the sizes the tables were built with.

/// Longest vocabulary token in bytes, in every supported encoding; longer pieces can never be a single token.
pub const MAX_TOKEN_BYTES: usize = 128;
/// Bytes of a token stored inline in its vocabulary slot (8-byte head + 4-byte tail).
pub const INLINE_TOKEN_BYTES: usize = 12;

/// Vocabulary slot second word layout: bits 0..32 tail bytes 8..12, 32..56 token id, 56..64 length.
pub const VOCAB_SLOT_ID_SHIFT: u32 = 32;
pub const VOCAB_SLOT_LEN_SHIFT: u32 = 56;
pub const VOCAB_SLOT_ID_MASK: u64 = 0x00FF_FFFF << VOCAB_SLOT_ID_SHIFT;

/// Merge-pair slot layout: bits 0..18 merged token id, 18..54 pair key (left << 18 | right).
pub const PAIR_ID_BITS: u32 = 18;
pub const PAIR_EMPTY_SLOT: u64 = u64::MAX;
/// No insertion probed beyond this slot. Empty slots also have this bit set.
pub const PAIR_STOP: u64 = 1 << 63;
// A stop flag must fit above both IDs and the rank. Masking it off an empty slot
// must still leave a key outside the valid range, including the pair (0, 0).
const _: () = {
    assert!(PAIR_ID_BITS * 3 < 63);
    assert!(PAIR_EMPTY_SLOT & PAIR_STOP != 0);
    assert!((PAIR_EMPTY_SLOT & !PAIR_STOP) >> (PAIR_ID_BITS * 3) != 0);
};

#[inline(always)]
pub const fn vocab_slot_for(head: u64, tail: u32, len: usize, table_bits: u32) -> usize {
    let mixed = head.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((tail as u64) | ((len as u64) << 32));
    (mixed.wrapping_mul(0xD6E8_FEB8_6659_FD93) >> (64 - table_bits)) as usize
}

#[inline(always)]
pub const fn pair_key(left: u32, right: u32) -> u64 {
    ((left as u64) << PAIR_ID_BITS) | right as u64
}

#[inline(always)]
pub const fn pair_slot_for(key: u64, table_bits: u32) -> usize {
    (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - table_bits)) as usize
}

/// Byte context in which a character may start merging as one part (see `build.rs`): the byte before it is a
/// continuation byte and the byte after it starts a multibyte sequence, or the slice ends there.
#[inline(always)]
pub const fn is_continuation_byte(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

#[inline(always)]
pub const fn starts_multibyte_sequence(byte: u8) -> bool {
    byte >= 0xC0
}
