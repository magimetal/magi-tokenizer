// Hand-written matchers for the pretokenization regexes of each encoding. They return the same pieces as
// tiktoken's fancy-regex search, alternative by alternative. o200k_base:
//
//   [^\r\n\p{L}\p{N}]?[\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}]*[\p{Ll}\p{Lm}\p{Lo}\p{M}]+(?i:'s|'t|'re|'ve|'m|'ll|'d)?
// | [^\r\n\p{L}\p{N}]?[\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}]+[\p{Ll}\p{Lm}\p{Lo}\p{M}]*(?i:'s|'t|'re|'ve|'m|'ll|'d)?
// | \p{N}{1,3}
// |  ?[^\s\p{L}\p{N}]+[\r\n/]*
// | \s*[\r\n]+
// | \s+(?!\S)
// | \s+
//
// cl100k_base:
//
//   '(?i:[sdmt]|ll|ve|re)
// | [^\r\n\p{L}\p{N}]?+\p{L}++
// | \p{N}{1,3}+
// |  ?[^\s\p{L}\p{N}]++[\r\n]*+
// | \s++$
// | \s*[\r\n]
// | \s+(?!\S)
// | \s
//
// r50k_base, p50k_base and p50k_edit:
//
//   '(?:[sdmt]|ll|ve|re)
// |  ?\p{L}++
// |  ?\p{N}++
// |  ?[^\s\p{L}\p{N}]++
// | \s++$
// | \s+(?!\S)
// | \s
//
// Matching order and backtracking follow the scanner design of toks (Apache-2.0, Copyright 2026 Actual
// Computer Inc.), src/core/k3_o200k_c.c and src/core/kernels.h, rewritten in Rust for magi-tokenizer.
// Atoms are Unicode scalars; input is valid UTF-8 because callers pass `&str`.

use crate::unicode_classes::{ASCII_CLASSES, BLOCK_CLASSES, BLOCK_INDEX};
use std::marker::PhantomData;

/// A pretokenizer: where the piece starting at `pos` ends (`pos < text.len()`).
pub(crate) trait Scanner {
    const TRIPLES: bool = true;
    fn piece_end(text: &[u8], pos: usize) -> usize;
}

pub(crate) struct O200kScanner;

impl Scanner for O200kScanner {
    #[inline(always)]
    fn piece_end(text: &[u8], pos: usize) -> usize {
        o200k_piece_end(text, pos)
    }
}

#[cfg(feature = "cl100k_base")]
pub(crate) struct Cl100kScanner;

#[cfg(feature = "cl100k_base")]
impl Scanner for Cl100kScanner {
    #[inline(always)]
    fn piece_end(text: &[u8], pos: usize) -> usize {
        cl100k_piece_end(text, pos)
    }
}

/// Scanner of `r50k_base`, `p50k_base` and `p50k_edit`, which share one pattern.
#[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
pub(crate) struct R50kScanner;

#[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
impl Scanner for R50kScanner {
    const TRIPLES: bool = false;
    #[inline(always)]
    fn piece_end(text: &[u8], pos: usize) -> usize {
        r50k_piece_end(text, pos)
    }
}

const BASE_MASK: u8 = 0x07;
const PUNCTUATION: u8 = 0;
const LETTER: u8 = 1;
const NUMBER: u8 = 2;
const SPACE: u8 = 3;
const NEWLINE: u8 = 4;
/// `[\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}]`
const UPPER: u8 = 0x08;
/// `[\p{Ll}\p{Lm}\p{Lo}\p{M}]`
const LOWER: u8 = 0x10;
const CASED: u8 = UPPER | LOWER;
/// U+017F LATIN SMALL LETTER LONG S, which `(?i:'s)` also matches.
const LONG_S: u32 = 0x017F;

// `atom_at` indexes BLOCK_CLASSES with `block << 8 | low byte`; every block index must name a full 256-entry block.
const _: () = {
    let mut i = 0;
    while i < BLOCK_INDEX.len() {
        assert!((BLOCK_INDEX[i] as usize + 1) * 256 <= BLOCK_CLASSES.len());
        i += 1;
    }
};
const _: () = assert!(BLOCK_INDEX.len() << 8 == 0x110000);

/// Class byte, scalar value and UTF-8 length of the scalar starting at `pos` (`pos < text.len()`).
#[inline(always)]
fn atom_at(text: &[u8], pos: usize) -> (u8, u32, usize) {
    let lead = text[pos];
    if lead < 0x80 {
        return (ASCII_CLASSES[lead as usize], lead as u32, 1);
    }
    multibyte(text, pos, lead)
}

#[inline]
fn multibyte(text: &[u8], pos: usize, lead: u8) -> (u8, u32, usize) {
    let continuation = |offset: usize| (text[pos + offset] & 0x3F) as u32;
    let (scalar, len) = if lead < 0xE0 {
        (((lead & 0x1F) as u32) << 6 | continuation(1), 2)
    } else if lead < 0xF0 {
        (((lead & 0x0F) as u32) << 12 | continuation(1) << 6 | continuation(2), 3)
    } else {
        (((lead & 0x07) as u32) << 18 | continuation(1) << 12 | continuation(2) << 6 | continuation(3), 4)
    };
    let block = BLOCK_INDEX[(scalar >> 8) as usize] as usize;
    (BLOCK_CLASSES[block << 8 | (scalar & 0xFF) as usize], scalar, len)
}

#[inline(always)]
fn class_at(text: &[u8], pos: usize) -> (u8, usize) {
    let lead = text[pos];
    if lead < 0x80 {
        return (ASCII_CLASSES[lead as usize], 1);
    }
    let (class, _, len) = multibyte(text, pos, lead);
    (class, len)
}

// Fixed-width reductions let LLVM use vector comparisons without requiring target intrinsics.
#[inline(always)]
fn ascii_block<const LO: u8, const HI: u8>(block: &[u8; 16]) -> bool {
    block.iter().fold(true, |ok, &c| ok & (c.wrapping_sub(LO) <= HI - LO))
}

// Count a short ASCII letter prefix in one word. Clear high bits before adding so
// lanes cannot carry; the original high bits stop the run at any non-ASCII byte.
#[inline(always)]
fn ascii_letters<const CASELESS: bool>(text: &[u8], pos: usize) -> usize {
    let Some(&word) = text[pos..].first_chunk::<8>() else { return pos; };
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let original = u64::from_le_bytes(word);
    let lower = (original & !HIGH) | if CASELESS { 0x2020_2020_2020_2020 } else { 0 };
    let below = !(lower + 0x1f1f_1f1f_1f1f_1f1f);
    let above = lower + 0x0505_0505_0505_0505;
    let stop = (original | below | above) & HIGH;
    if stop == 0 { skip_lower(text, pos + 8) } else { pos + (stop.trailing_zeros() / 8) as usize }
}

#[inline(never)]
fn skip_lower(text: &[u8], mut pos: usize) -> usize {
    while let Some(block) = text[pos..].first_chunk::<16>() {
        if !ascii_block::<b'a', b'z'>(block) { break; }
        pos += 16;
    }
    pos
}

// On a UTF-8 boundary these prefixes cover U+4E00..=U+9FFF exactly.
// These letters are both upper and lower for the o200k alternatives.
#[inline(never)]
fn skip_ideographs(text: &[u8], mut pos: usize) -> usize {
    while let Some(&prefix) = text[pos..].first_chunk::<2>() {
        if !(0xe4b8..=0xe9bf).contains(&u16::from_be_bytes(prefix)) { break; }
        pos += 3;
    }
    pos
}

/// End of the maximal run of atoms whose class has any bit of `flags`, starting at `from`.
#[inline(always)]
fn flag_run_end(text: &[u8], mut end: usize, flags: u8) -> usize {
    if flags == LOWER { end = ascii_letters::<false>(text, end); }
    while end < text.len() {
        let (class, len) = class_at(text, end);
        if class & flags == 0 {
            break;
        }
        end += len;
    }
    end
}

/// End of the maximal run of atoms with base class `base`, starting at `from`.
#[inline(always)]
fn base_run_end(text: &[u8], mut end: usize, base: u8) -> usize {
    if base == LETTER { end = ascii_letters::<true>(text, end); }
    while end < text.len() {
        let (class, len) = class_at(text, end);
        if class & BASE_MASK != base {
            break;
        }
        end += len;
        if base == LETTER && len == 3 { end = skip_ideographs(text, end); }
    }
    end
}

/// End of `(?i:'s|'t|'re|'ve|'m|'ll|'d)` at `pos`, or `pos` when no contraction suffix follows.
#[inline(always)]
fn contraction_end(text: &[u8], pos: usize) -> usize {
    if pos + 1 >= text.len() || text[pos] != b'\'' {
        return pos;
    }
    let (_, first, first_len) = atom_at(text, pos + 1);
    let second_pos = pos + 1 + first_len;
    match first {
        0x73 | 0x53 | 0x74 | 0x54 | 0x6D | 0x4D | 0x64 | 0x44 | LONG_S => second_pos,
        0x72 | 0x52 | 0x76 | 0x56 | 0x6C | 0x4C if second_pos < text.len() => {
            let second = text[second_pos] | 0x20;
            let wanted = if first | 0x20 == 0x6C { b'l' } else { b'e' };
            if second == wanted { second_pos + 1 } else { pos }
        }
        _ => pos,
    }
}

/// Both letter alternatives at `start`, whose atom has class `class` and length `len` and is cased.
/// Returns (first alternative end, second alternative end), 0 meaning no match.
#[inline(always)]
fn letter_alternatives_end(text: &[u8], start: usize, mut class: u8, mut len: usize) -> (usize, usize) {
    let mut upper_end = start;
    let mut last_lower_end = 0;
    while class & UPPER != 0 {
        if class & LOWER != 0 {
            last_lower_end = upper_end + len;
        }
        upper_end += len;
        if upper_end == start + 12 {
            let next = skip_ideographs(text, upper_end);
            if next != upper_end {
                upper_end = next;
                last_lower_end = next;
            }
        }
        class = 0;
        if upper_end < text.len() {
            (class, len) = class_at(text, upper_end);
        }
    }
    if class & LOWER != 0 {
        return (contraction_end(text, flag_run_end(text, upper_end + len, LOWER)), 0);
    }
    if last_lower_end != 0 {
        return (contraction_end(text, last_lower_end), 0);
    }
    if upper_end > start {
        return (0, contraction_end(text, upper_end));
    }
    (0, 0)
}

// A homogeneous space block cannot change the last newline. Keep its final
// byte available for the whitespace lookahead when a non-space follows.
#[inline(never)]
fn skip_spaces(text: &[u8], mut end: usize) -> usize {
    while text[end..].starts_with(&[b' '; 32]) { end += 32; }
    end
}

// Return run end, start of its last scalar, and end of its last CR or LF (if any).
#[inline(always)]
fn whitespace_run(text: &[u8], pos: usize) -> (usize, usize, usize) {
    let mut end = pos;
    let mut last_newline_end = 0;
    let mut last_start = pos;
    if text[pos..].starts_with(&[b' '; 8]) {
        end = skip_spaces(text, pos + 8);
        last_start = end - 1;
    }
    while end < text.len() {
        let (class, len) = class_at(text, end);
        match class & BASE_MASK {
            SPACE => {}
            NEWLINE => last_newline_end = end + len,
            _ => break,
        }
        last_start = end;
        end += len;
    }
    (end, last_start, last_newline_end)
}

/// `\s*[\r\n]+|\s+(?!\S)|\s+` at `pos`.
#[inline(never)]
fn whitespace_end(text: &[u8], pos: usize) -> usize {
    let (end, last_start, last_newline_end) = whitespace_run(text, pos);
    if last_newline_end != 0 {
        last_newline_end
    } else if end == text.len() || last_start == pos {
        end
    } else {
        last_start
    }
}

/// End of `\p{N}{1,3}` whose first atom ends at `second`.
#[inline(always)]
fn number_piece_end(text: &[u8], second: usize) -> usize {
    let mut end = second;
    for _ in 0..2 {
        if end >= text.len() {
            break;
        }
        let (class, len) = class_at(text, end);
        if class & BASE_MASK != NUMBER {
            break;
        }
        end += len;
    }
    end
}

/// End of the o200k_base piece that starts at `pos` (`pos < text.len()`).
#[inline(always)]
fn o200k_piece_end(text: &[u8], pos: usize) -> usize {
    let (class, scalar, first_len) = atom_at(text, pos);
    let second = pos + first_len;
    let end = match class & BASE_MASK {
        LETTER => {
            let (first_alternative, second_alternative) = letter_alternatives_end(text, pos, class, first_len);
            first_alternative.max(second_alternative)
        }
        NUMBER => number_piece_end(text, second),
        base @ (PUNCTUATION | SPACE) => prefixed_piece_end(text, pos, base, class, scalar, second),
        _ => whitespace_end(text, pos),
    };
    // Every alternative above ends past `pos`; the guard keeps the scan loop finite regardless.
    if end > pos { end } else { second }
}

/// A piece starting with a punctuation or whitespace atom, which may prefix a letter piece.
#[inline(always)]
fn prefixed_piece_end(text: &[u8], pos: usize, base: u8, class: u8, scalar: u32, second: usize) -> usize {
    let (second_class, second_len) = if second < text.len() { class_at(text, second) } else { (0xFF, 0) };
    let mut prefixed_second_alternative = 0;
    if second < text.len() && second_class & CASED != 0 {
        let (first_alternative, second_alternative) =
            letter_alternatives_end(text, second, second_class, second_len);
        if first_alternative != 0 {
            return first_alternative;
        }
        prefixed_second_alternative = second_alternative;
    }
    if class & CASED != 0 {
        // A combining mark: the first alternative without the optional prefix always matches.
        let (first_alternative, _) = letter_alternatives_end(text, pos, class, second - pos);
        if first_alternative != 0 {
            return first_alternative;
        }
    }
    if prefixed_second_alternative != 0 {
        return prefixed_second_alternative;
    }
    let mut end = if base == PUNCTUATION {
        base_run_end(text, second, PUNCTUATION)
    } else if scalar == 0x20 && second < text.len() && second_class & BASE_MASK == PUNCTUATION {
        base_run_end(text, second + second_len, PUNCTUATION)
    } else {
        return whitespace_end(text, pos);
    };
    while end < text.len() && matches!(text[end], b'\r' | b'\n' | b'/') {
        end += 1;
    }
    end
}

/// End of the run of `[\r\n]` atoms starting at `end`.
#[cfg(feature = "cl100k_base")]
#[inline(always)]
fn newline_run_end(text: &[u8], mut end: usize) -> usize {
    while end < text.len() && matches!(text[end], b'\r' | b'\n') {
        end += 1;
    }
    end
}

/// End of the cl100k_base piece that starts at `pos` (`pos < text.len()`).
#[cfg(feature = "cl100k_base")]
#[inline(always)]
fn cl100k_piece_end(text: &[u8], pos: usize) -> usize {
    let (class, scalar, first_len) = atom_at(text, pos);
    let second = pos + first_len;
    let base = class & BASE_MASK;
    let end = match base {
        LETTER => base_run_end(text, second, LETTER),
        NUMBER => number_piece_end(text, second),
        PUNCTUATION | SPACE => {
            // `'(?i:[sdmt]|ll|ve|re)` is the same suffix set as o200k_base's contractions.
            let contraction = contraction_end(text, pos);
            if contraction > pos {
                return contraction;
            }
            let (second_class, second_len) = if second < text.len() { class_at(text, second) } else { (0xFF, 0) };
            // `[^\r\n\p{L}\p{N}]?+\p{L}++`: the optional atom is taken whenever it can be, so letters must follow it.
            if second_class & BASE_MASK == LETTER {
                base_run_end(text, second + second_len, LETTER)
            } else if base == PUNCTUATION {
                newline_run_end(text, base_run_end(text, second, PUNCTUATION))
            } else if scalar == 0x20 && second_class & BASE_MASK == PUNCTUATION {
                newline_run_end(text, base_run_end(text, second + second_len, PUNCTUATION))
            } else {
                cl100k_whitespace_end(text, pos)
            }
        }
        _ => cl100k_whitespace_end(text, pos),
    };
    // Every alternative above ends past `pos`; the guard keeps the scan loop finite regardless.
    if end > pos { end } else { second }
}

/// `\s++$|\s*[\r\n]|\s+(?!\S)|\s` at `pos`.
#[cfg(feature = "cl100k_base")]
#[inline(always)]
fn cl100k_whitespace_end(text: &[u8], pos: usize) -> usize {
    let (end, last_start, last_newline_end) = whitespace_run(text, pos);
    if end == text.len() {
        end
    } else if last_newline_end != 0 {
        last_newline_end
    } else if last_start == pos {
        end
    } else {
        last_start
    }
}

/// End of the r50k_base piece that starts at `pos` (`pos < text.len()`). p50k_base and p50k_edit use the same
/// pattern.
#[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
#[inline(always)]
fn r50k_piece_end(text: &[u8], pos: usize) -> usize {
    let (class, scalar, first_len) = atom_at(text, pos);
    let second = pos + first_len;
    let end = match class & BASE_MASK {
        base @ (LETTER | NUMBER) => base_run_end(text, second, base),
        PUNCTUATION => {
            let contraction = case_sensitive_contraction_end(text, pos);
            if contraction > pos { contraction } else { base_run_end(text, second, PUNCTUATION) }
        }
        // ` ?` is U+0020 only: it prefixes a letter, number or punctuation run.
        SPACE if scalar == 0x20 && second < text.len() => {
            let (second_class, second_len) = class_at(text, second);
            match second_class & BASE_MASK {
                base @ (LETTER | NUMBER | PUNCTUATION) => base_run_end(text, second + second_len, base),
                _ => r50k_whitespace_end(text, pos),
            }
        }
        _ => r50k_whitespace_end(text, pos),
    };
    // Every alternative above ends past `pos`; the guard keeps the scan loop finite regardless.
    if end > pos { end } else { second }
}

/// End of the case-sensitive `'(?:[sdmt]|ll|ve|re)` at `pos`, or `pos` when no contraction starts there.
#[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
#[inline(always)]
fn case_sensitive_contraction_end(text: &[u8], pos: usize) -> usize {
    match &text[pos..] {
        [b'\'', b's' | b'd' | b'm' | b't', ..] => pos + 2,
        [b'\'', b'l', b'l', ..] | [b'\'', b'v' | b'r', b'e', ..] => pos + 3,
        _ => pos,
    }
}

/// `\s++$|\s+(?!\S)|\s` at `pos`.
#[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
#[inline(always)]
fn r50k_whitespace_end(text: &[u8], pos: usize) -> usize {
    let (end, last_start, _) = whitespace_run(text, pos);
    if end == text.len() || last_start == pos { end } else { last_start }
}

/// Iterator over pretokenized pieces of a string, for the encoding that produced it.
#[derive(Clone, Debug)]
pub struct Pieces<'a> {
    text: &'a str,
    pos: usize,
    piece_end: fn(&[u8], usize) -> usize,
}

impl<'a> Pieces<'a> {
    pub(crate) fn new<S: Scanner>(text: &'a str) -> Self {
        Self { text, pos: 0, piece_end: S::piece_end }
    }
}

impl<'a> Iterator for Pieces<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        if self.pos >= self.text.len() {
            return None;
        }
        let start = self.pos;
        self.pos = (self.piece_end)(self.text.as_bytes(), start);
        // Piece boundaries are scalar boundaries, so the slice is valid UTF-8.
        Some(&self.text[start..self.pos])
    }
}

impl core::iter::FusedIterator for Pieces<'_> {}

/// `Pieces` with the scanner fixed at compile time, for the encoding loops. Yields bytes: piece ends are character
/// boundaries, so the `str` slicing checks are skipped.
pub(crate) struct ScannedPieces<'a, S> {
    text: &'a [u8],
    pos: usize,
    scanner: PhantomData<S>,
}

impl<'a, S: Scanner> ScannedPieces<'a, S> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self { text: text.as_bytes(), pos: 0, scanner: PhantomData }
    }

    // Consume only complete ASCII triples. Leave mixed numeric scalars and partial tails
    // to the ordinary scanner. A missing vocabulary entry does not advance the cursor.
    #[inline(never)]
    pub(crate) fn digit_groups<V: crate::Vocabulary, const EMIT: bool>(&mut self, out: &mut Vec<u32>) -> usize {
        let start = self.pos;
        while let Some(block) = self.text[self.pos..].first_chunk::<16>() {
            if !ascii_block::<b'0', b'9'>(block) { break; }
            for triple in block.as_chunks::<3>().0 {
                let Some(id) = crate::tables::token_id_for_bytes::<V>(triple) else {
                    return (self.pos - start) / 3;
                };
                if EMIT { out.push(id); }
                self.pos += 3;
            }
        }
        (self.pos - start) / 3
    }
}

impl<'a, S: Scanner> Iterator for ScannedPieces<'a, S> {
    type Item = &'a [u8];

    #[inline]
    fn next(&mut self) -> Option<&'a [u8]> {
        if self.pos >= self.text.len() {
            return None;
        }
        let start = self.pos;
        self.pos = S::piece_end(self.text, start);
        Some(&self.text[start..self.pos])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_blocks_preserve_newlines_and_lookahead() {
        let pos = "😃".len();
        for n in [0, 1, 7, 8, 9, 39, 40, 41, 71, 72, 73, 128] {
            for prefix in ["", "\t", "\r\n", "\u{2003}", "      \u{2003}"] {
                for suffix in ["", "\r\n  ", "\t", "\u{3000}"] {
                    let run = format!("{prefix}{}{suffix}", " ".repeat(n));
                    if run.is_empty() { continue; }
                    let end = pos + run.len();
                    let last = pos + run.char_indices().next_back().unwrap().0;
                    let newline = run.rfind(['\r', '\n']).map(|i| pos + i + 1);
                    for tail in ["", "abc"] {
                        let text = format!("😃{run}{tail}");
                        let bytes = text.as_bytes();
                        let plain = if tail.is_empty() || last == pos { end } else { last };
                        let with_newline = newline.unwrap_or(plain);
                        assert_eq!(whitespace_end(bytes, pos), with_newline, "{text:?}");
                        #[cfg(feature = "cl100k_base")]
                        assert_eq!(cl100k_whitespace_end(bytes, pos),
                            if tail.is_empty() { end } else { with_newline }, "{text:?}");
                        #[cfg(any(feature = "r50k_base", feature = "p50k_base"))]
                        assert_eq!(r50k_whitespace_end(bytes, pos), plain, "{text:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn ascii_skip_stops_at_first_ineligible_byte() {
        for len in 0..=48 {
            for byte in 0..=255u8 {
                let mut bytes = [b'a'; 64];
                bytes[len] = byte;
                let lower = ascii_letters::<false>(&bytes, 0);
                let either = ascii_letters::<true>(&bytes, 0);
                assert!(bytes[..lower].iter().all(u8::is_ascii_lowercase));
                assert!(bytes[..either].iter().all(u8::is_ascii_alphabetic));
                if len < 8 && !byte.is_ascii_alphabetic() { assert_eq!(either, len); }
            }
        }
    }
}
