// Byte-pair merging of one pretokenized piece. Matches tiktoken exactly: repeatedly merge the adjacent pair whose
// merged token has the lowest rank, leftmost first. Parts are always vocabulary tokens, so "the rank of the
// concatenated bytes" equals the pair table's merged id for (left token, right token).

use crate::tables::{
    NO_MERGE, Vocabulary, byte_merge_rank, merge_rank, ordinary_token_bytes, premerged_char, token_id_for_bytes,
};

/// Short pieces fit in stack arrays. Every token is at most this long.
const SHORT_PIECE_BYTES: usize = 128;
/// Long pieces are encoded as overlapping windows of FIRST_WINDOW_BYTES; a window doubles while no stitch point is
/// found, up to MAX_WINDOW_BYTES, after which the whole piece is merged directly. The size sets how windows of
/// periodic text advance, so it decides whether they recur and hit the cache: measured on long runs, 128 beat 64,
/// and 48 or 96 were six times slower.
const FIRST_WINDOW_BYTES: usize = 128;
const MAX_WINDOW_BYTES: usize = 4096;
/// A new window reaches back over the last `window / OVERLAP_DIVISOR` bytes of the encoding so far.
const OVERLAP_DIVISOR: usize = 8;

// Index math below relies on these: short pieces fit stack arrays and u8 links with a power-of-two position mask,
// a window that misses 'done' grows past it after one doubling.
const _: () = {
    assert!(SHORT_PIECE_BYTES.is_power_of_two() && SHORT_PIECE_BYTES <= u8::MAX as usize);
    assert!(crate::table_hash::MAX_TOKEN_BYTES <= SHORT_PIECE_BYTES);
    assert!(FIRST_WINDOW_BYTES >= SHORT_PIECE_BYTES && MAX_WINDOW_BYTES <= u32::MAX as usize);
};

#[derive(Clone, Copy, Default)]
struct Hit<'a> {
    bytes: &'a [u8],
    output: usize,
    count: usize,
}

// Cache only misses on large segments. A hit refers to bytes and output within this call;
// no pointer into the output survives a push, reallocation, or rollback of a later piece.
#[inline]
pub(crate) fn segment<V: Vocabulary, const EMIT: bool, S: crate::Scanner>(
    mut pieces: crate::ScannedPieces<'_, S>, len: usize, out: &mut Vec<u32>,
) -> usize {
    let mut buffers = WindowBuffers::default();
    let mut cache = Vec::new();
    let mut total = 0;
    while let Some(piece) = pieces.next() {
        if piece.len() > SHORT_PIECE_BYTES {
            if EMIT {
                encode_long_piece::<V>(piece, out, &mut buffers);
            } else {
                total += count_long_piece::<V>(piece, &mut buffers);
            }
        } else if let Some(id) = token_id_for_bytes::<V>(piece) {
            if EMIT { out.push(id); }
            if S::TRIPLES && piece.len() == 3 && piece[0].is_ascii_digit() {
                total += pieces.digit_groups::<V, EMIT>(out);
            }
            total += 1;
        } else if let &[a, b] = piece {
            // A two-byte miss has no possible merge. Avoid the short-piece arrays.
            if EMIT {
                let singles = V::byte_tokens();
                out.extend_from_slice(&[singles[a as usize], singles[b as usize]]);
            }
            total += 2;
        } else if len >= 8192 && piece.len() >= 4 {
            if cache.is_empty() { cache.resize(128, Hit::default()); }
            let slot = piece_slot(piece);
            let hit = cache[slot];
            if hit.bytes == piece {
                if EMIT { out.extend_from_within(hit.output..hit.output + hit.count); }
                total += hit.count;
            } else {
                let output = out.len();
                let count = merge_miss::<V, EMIT>(piece, out);
                cache[slot] = Hit { bytes: piece, output, count };
                total += count;
            }
        } else {
            total += merge_miss::<V, EMIT>(piece, out);
        }
    }
    total
}

#[inline]
fn piece_slot(bytes: &[u8]) -> usize {
    let a = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let b = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
    ((a ^ b.rotate_left(13) ^ bytes.len() as u32).wrapping_mul(0x9e37_79b9) >> 25) as usize
}

// Exact lookup missed the whole piece, so three remaining tokens can merge at most once.
#[inline(always)]
fn finish_three<const EMIT: bool>(ids: [u32; 3], left: u32, right: u32, out: &mut Vec<u32>) -> usize {
    if left == NO_MERGE && right == NO_MERGE {
        if EMIT { out.extend_from_slice(&ids); }
        return 3;
    }
    if EMIT {
        let pair = if left <= right { [left, ids[2]] } else { [ids[0], right] };
        out.extend_from_slice(&pair);
    }
    2
}

#[inline(never)]
fn merge_miss<V: Vocabulary, const EMIT: bool>(piece: &[u8], out: &mut Vec<u32>) -> usize {
    let single = |x: u8| V::byte_tokens()[x as usize];
    if let &[a, b, c] = piece {
        let ids = [single(a), single(b), single(c)];
        return finish_three::<EMIT>(ids, byte_merge_rank::<V>(a, b), byte_merge_rank::<V>(b, c), out);
    }
    // Pick the leftmost minimum, then recompute only ranks touching the merged pair.
    if let &[a, b, c, d] = piece {
        let ab = byte_merge_rank::<V>(a, b);
        let bc = byte_merge_rank::<V>(b, c);
        let cd = byte_merge_rank::<V>(c, d);
        if ab.min(bc).min(cd) == NO_MERGE {
            if EMIT { out.extend_from_slice(&[single(a), single(b), single(c), single(d)]); }
            return 4;
        }
        let (ids, left, right) = if ab <= bc && ab <= cd {
            ([ab, single(c), single(d)], merge_rank::<V>(ab, single(c)), cd)
        } else if bc <= cd {
            ([single(a), bc, single(d)], merge_rank::<V>(single(a), bc), merge_rank::<V>(bc, single(d)))
        } else {
            ([single(a), single(b), cd], ab, merge_rank::<V>(single(b), cd))
        };
        return finish_three::<EMIT>(ids, left, right, out);
    }
    let mut tokens = [0; SHORT_PIECE_BYTES];
    let count = merge_short_piece::<V>(piece, &mut tokens);
    if EMIT { out.extend_from_slice(&tokens[..count]); }
    count
}

// Overlap identical encodings translated by one stride. A shared token at the same
// absolute byte end proves the stitch; the next stitch is its translation. Both real
// ends (including a partial final repetition) come from the sample. Never emit on failure.
fn periodic<V: Vocabulary>(piece: &[u8], buffers: &mut WindowBuffers, out: Option<&mut Vec<u32>>) -> Option<usize> {
    #[cfg(feature = "harness")]
    if crate::harness::forcing_window_failure() { return None; }
    let period = (1..=64).find(|&p| piece[..64] == piece[p..p + 64])?;
    if piece[period..] != piece[..piece.len() - period] { return None; }
    let stride = period * 512usize.div_ceil(period);
    let extra = piece.len() / stride - 2;
    let sample = &piece[..piece.len() - extra * stride];
    let mut ids = Vec::new();
    if !merge_in_windows::<V>(sample, buffers, |part| ids.extend_from_slice(part)) { return None; }
    let mut left = 0;
    let mut shifted = stride + ordinary_token_bytes::<V>(ids[0]).len();
    let mut end = 0;
    for (right, &id) in ids.iter().enumerate() {
        end += ordinary_token_bytes::<V>(id).len();
        while shifted < end {
            left += 1;
            shifted += ordinary_token_bytes::<V>(ids[left]).len();
        }
        if shifted == end && ids[left] == id {
            let count = ids.len() + extra * (right - left);
            if let Some(out) = out {
                out.reserve(count);
                out.extend_from_slice(&ids[..=right]);
                for _ in 0..extra { out.extend_from_slice(&ids[left + 1..=right]); }
                out.extend_from_slice(&ids[right + 1..]);
            }
            return Some(count);
        }
    }
    None
}

fn count_long_piece<V: Vocabulary>(piece: &[u8], buffers: &mut WindowBuffers) -> usize {
    if piece.len() >= 8192 && let Some(count) = periodic::<V>(piece, buffers, None) {
        return count;
    }
    let mut count = 0;
    if !merge_in_windows::<V>(piece, buffers, |tokens| count += tokens.len()) {
        #[cfg(feature = "harness")]
        crate::harness::record_fallback();
        count = 0;
        merge_long_piece::<V>(piece, |_| count += 1);
    }
    count
}

#[inline]
fn encode_short_piece<V: Vocabulary>(piece: &[u8], out: &mut Vec<u32>) {
    if let Some(id) = token_id_for_bytes::<V>(piece) {
        out.push(id);
    } else {
        merge_miss::<V, true>(piece, out);
    }
}

fn encode_long_piece<V: Vocabulary>(piece: &[u8], out: &mut Vec<u32>, buffers: &mut WindowBuffers) {
    if piece.len() >= 8192 && periodic::<V>(piece, buffers, Some(out)).is_some() { return; }
    let base = out.len();
    if !merge_in_windows::<V>(piece, buffers, |tokens| out.extend_from_slice(tokens)) {
        #[cfg(feature = "harness")]
        crate::harness::record_fallback();
        out.truncate(base);
        merge_long_piece::<V>(piece, |id| out.push(id));
    }
}

/// How far before `done` a window can start: its overlap plus one token, since it starts at a token boundary.
/// Tokens ending at least this far back are final.
const REACH_BACK_BYTES: usize = MAX_WINDOW_BYTES / OVERLAP_DIVISOR + SHORT_PIECE_BYTES;
/// Pending tokens are checked for final ones once there are this many.
const COMMIT_BATCH_TOKENS: usize = 4096;

/// Scratch space of `merge_in_windows`, kept across the long pieces of one text so each piece reuses the
/// allocations of the ones before it instead of making its own.
#[derive(Default)]
pub(crate) struct WindowBuffers {
    /// Pending tokens. Reconstruct offsets only inside the overlap.
    tokens: Vec<u32>,
    cache: Vec<MergedWindow>,
}

/// Passes the exact encoding of a long piece to `commit`, in order and in batches, as overlapping windows each
/// merged on their own. If the encoding built so far and the next window's encoding contain the same token at the
/// same position, the encoding so far up to that token followed by the window's tokens after it is the exact
/// encoding of the combined text: both sides are exact encodings, and BPE never merges across a token that both
/// sides agree on (see the `bpe` crate README, "Properties of BPE"). Windows with identical bytes reuse an earlier
/// merge.
///
/// Returns false when a stretch has no stitch point within MAX_WINDOW_BYTES. A prefix may already have been
/// committed; the caller discards it and merges the whole piece instead.
pub(crate) fn merge_in_windows<V: Vocabulary>(
    piece: &[u8],
    buffers: &mut WindowBuffers,
    mut commit: impl FnMut(&[u32]),
) -> bool {
    // Cached ranges may point into an earlier piece. Empty ranges cannot match.
    let WindowBuffers { tokens, cache } = buffers;
    tokens.clear();
    if cache.is_empty() { cache.resize_with(WINDOW_CACHE_SLOTS, MergedWindow::default); }
    for merged in cache.iter_mut() {
        merged.range = 0..0;
    }
    let mut window_bytes = FIRST_WINDOW_BYTES;
    let mut done = 0;
    #[cfg(feature = "harness")]
    let mut stitches = 0;
    while done < piece.len() {
        #[cfg(feature = "harness")]
        if crate::harness::window_merge_forced_to_fail(stitches) {
            return false;
        }
        // Start the window where a token of the encoding so far starts: the window's merges then begin from the
        // same position. The retained suffix reaches at least as far back as any new window.
        let (first_overlap, start) = overlap::<V>(tokens, done, window_bytes / OVERLAP_DIVISOR);
        let window = start..(start + window_bytes).min(piece.len());
        // A long first token can pin `start` so the window cannot reach past `done`; grow until it does. Tokens are
        // at most SHORT_PIECE_BYTES long, so this stops well before MAX_WINDOW_BYTES.
        if window.end <= done {
            window_bytes *= 2;
            continue;
        }
        let bytes = &piece[window.clone()];
        let merged = &mut cache[window_cache_slot(bytes)];
        if piece[merged.range.clone()] != *bytes {
            merge_window::<V>(bytes, &mut merged.tokens);
            merged.range = window.clone();
        }
        match find_shared_token::<V>(&tokens[first_overlap..], &merged.tokens) {
            Some((done_index, window_index)) => {
                tokens.truncate(first_overlap + done_index + 1);
                tokens.extend_from_slice(&merged.tokens[window_index + 1..]);
            }
            // A window from the piece start is itself the exact encoding of everything up to its end.
            None if start == 0 => {
                tokens.clone_from(&merged.tokens);
            }
            None if window_bytes < MAX_WINDOW_BYTES => {
                window_bytes *= 2;
                continue;
            }
            None => return false,
        }
        done = window.end;
        #[cfg(feature = "harness")]
        {
            stitches += 1;
        }
        // Hard stretches are local: go back to cheap windows once a stitch succeeds.
        window_bytes = FIRST_WINDOW_BYTES;
        if tokens.len() >= COMMIT_BATCH_TOKENS {
            let (final_tokens, _) = overlap::<V>(tokens, done, REACH_BACK_BYTES);
            if final_tokens > 0 {
                commit(&tokens[..final_tokens]);
                tokens.drain(..final_tokens);
            }
        }
    }
    commit(tokens);
    true
}

/// Recently merged windows, direct-mapped by content hash. A hit is confirmed by comparing the bytes in full, so
/// periodic text whose windows recur at several phases reuses earlier merges instead of only the latest one.
const WINDOW_CACHE_SLOTS: usize = 16;

#[derive(Default)]
struct MergedWindow {
    /// Where in the piece the merged bytes came from; empty until the slot is filled.
    range: std::ops::Range<usize>,
    tokens: Vec<u32>,
}

fn window_cache_slot(bytes: &[u8]) -> usize {
    // Sample both ends for placement only. The hit check still compares every byte.
    let a = u64::from_le_bytes(bytes[..8].try_into().unwrap());
    let b = u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap());
    ((a ^ b.rotate_left(17) ^ bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 60) as usize
}

fn merge_window<V: Vocabulary>(window: &[u8], tokens: &mut Vec<u32>) {
    tokens.clear();
    if window.len() <= SHORT_PIECE_BYTES {
        encode_short_piece::<V>(window, tokens);
    } else {
        merge_long_piece::<V>(window, |id| tokens.push(id));
    }
}

// Walk backwards only to the token covering the requested overlap boundary.
fn overlap<V: Vocabulary>(tokens: &[u32], done: usize, bytes: usize) -> (usize, usize) {
    let target = done.saturating_sub(bytes);
    let (mut i, mut start) = (tokens.len(), done);
    while start > target && i > 0 {
        i -= 1;
        start -= ordinary_token_bytes::<V>(tokens[i]).len();
    }
    (i, start)
}

// Both slices begin at the same byte. Equal token and start imply equal end.
fn find_shared_token<V: Vocabulary>(done: &[u32], window: &[u32]) -> Option<(usize, usize)> {
    let (mut i, mut j, mut a, mut b) = (0, 0, 0, 0);
    while i < done.len() && j < window.len() {
        if a == b && done[i] == window[j] { return Some((i, j)); }
        if a <= b {
            a += ordinary_token_bytes::<V>(done[i]).len();
            i += 1;
        } else {
            b += ordinary_token_bytes::<V>(window[j]).len();
            j += 1;
        }
    }
    None
}

/// Below this length, shifting parts down after each merge is cheaper than linking them.
const LINKED_MERGE_BYTES: usize = 32;

/// Merges a piece of at most SHORT_PIECE_BYTES bytes; writes its tokens to the front of `tokens`, returns the count.
#[inline]
fn merge_short_piece<V: Vocabulary>(piece: &[u8], tokens: &mut [u32; SHORT_PIECE_BYTES]) -> usize {
    if piece.len() < LINKED_MERGE_BYTES { merge_by_shifting::<V>(piece, tokens) } else { merge_linked::<V>(piece, tokens) }
}

/// A part a merge starts from: `len` bytes at `start` in the piece, which are token `token`.
#[derive(Clone, Copy)]
struct StartingPart {
    start: usize,
    len: usize,
    token: u32,
}

/// Parts a merge starts from, in order: single bytes, except that a character `premerged_char` allows starts
/// whole. Its bytes would merge into it before joining a neighbor anyway, so the result is the same with fewer
/// merges: long pieces of 3-byte characters such as CJK need about a third of the parts.
fn starting_parts<V: Vocabulary>(piece: &[u8]) -> impl Iterator<Item = StartingPart> + '_ {
    let mut start = 0;
    std::iter::from_fn(move || {
        let &byte = piece.get(start)?;
        let (token, len) = premerged_char::<V>(piece, start).unwrap_or((V::byte_tokens()[byte as usize], 1));
        let part = StartingPart { start, len, token };
        start += len;
        Some(part)
    })
}

/// Rank of merging two adjacent starting parts; pairs of single bytes use the dense byte-pair table.
#[inline(always)]
fn starting_merge_rank<V: Vocabulary>(piece: &[u8], left: StartingPart, right: StartingPart) -> u32 {
    if left.len == 1 && right.len == 1 {
        byte_merge_rank::<V>(piece[left.start], piece[right.start])
    } else {
        merge_rank::<V>(left.token, right.token)
    }
}

/// Keeps parts packed at the front: after each merge the parts and ranks above it shift down by one, so each
/// minimum search covers only the live parts. `position` keeps the leftmost of tied ranks.
#[inline]
fn merge_by_shifting<V: Vocabulary>(piece: &[u8], tokens: &mut [u32; SHORT_PIECE_BYTES]) -> usize {
    // ranks[i]: rank of merging tokens[i] and tokens[i + 1].
    let mut ranks = [NO_MERGE; LINKED_MERGE_BYTES];
    let mut count = 0;
    let mut previous: Option<StartingPart> = None;
    for part in starting_parts::<V>(piece) {
        tokens[count] = part.token;
        if let Some(left) = previous {
            ranks[count - 1] = starting_merge_rank::<V>(piece, left, part);
        }
        previous = Some(part);
        count += 1;
    }
    while count > 1 {
        let live = &ranks[..count - 1];
        let best_rank = live.iter().copied().min().unwrap_or(NO_MERGE);
        if best_rank == NO_MERGE {
            break;
        }
        let best = live.iter().position(|&rank| rank == best_rank).unwrap_or(0);
        tokens[best] = best_rank;
        // At most LINKED_MERGE_BYTES elements: a plain loop beats a memmove call.
        for i in best + 1..count - 1 {
            tokens[i] = tokens[i + 1];
            ranks[i] = ranks[i + 1];
        }
        count -= 1;
        ranks[count - 1] = NO_MERGE;
        if best + 1 < count {
            ranks[best] = merge_rank::<V>(tokens[best], tokens[best + 1]);
        }
        if best > 0 {
            ranks[best - 1] = merge_rank::<V>(tokens[best - 1], tokens[best]);
        }
    }
    count
}

/// Parts stay in the slot of their first byte, linked by `next`/`prev`, so a merge moves nothing. `keys[i]` packs
/// the rank of merging part i with its successor above i, so the minimum key is the lowest rank and, among equal
/// ranks, the leftmost part. Merged-away and last parts hold u32::MAX. `block_min` keeps the minimum of each
/// KEY_BLOCK keys: a merge changes at most three keys, so only their blocks are rescanned.
fn merge_linked<V: Vocabulary>(piece: &[u8], tokens: &mut [u32; SHORT_PIECE_BYTES]) -> usize {
    const POSITION_BITS: u32 = SHORT_PIECE_BYTES.trailing_zeros();
    const NO_KEY: u32 = u32::MAX;
    const KEY_BLOCK: usize = 32;
    const BLOCKS: usize = SHORT_PIECE_BYTES / KEY_BLOCK;
    // A packed key (rank below 2^PAIR_ID_BITS) fits u32 and never equals NO_KEY.
    const { assert!(crate::table_hash::PAIR_ID_BITS + POSITION_BITS < 32) };
    const { assert!(SHORT_PIECE_BYTES.is_multiple_of(KEY_BLOCK)) };
    let key = |rank: u32, position: usize| {
        if rank == NO_MERGE { NO_KEY } else { rank << POSITION_BITS | position as u32 }
    };
    let len = piece.len();
    let mut keys = [NO_KEY; SHORT_PIECE_BYTES];
    let mut next = [0u8; SHORT_PIECE_BYTES];
    let mut prev = [0u8; SHORT_PIECE_BYTES];
    let mut count = 0;
    if piece.is_ascii() {
        // No character to start whole: the plain byte loop, which matters for long ASCII runs.
        for i in 0..len {
            tokens[i] = V::byte_tokens()[piece[i] as usize];
            next[i] = i as u8 + 1;
            prev[i] = (i as u8).wrapping_sub(1);
        }
        for i in 0..len - 1 {
            keys[i] = key(byte_merge_rank::<V>(piece[i], piece[i + 1]), i);
        }
        count = len;
    } else {
        let mut previous: Option<StartingPart> = None;
        for part in starting_parts::<V>(piece) {
            tokens[part.start] = part.token;
            next[part.start] = (part.start + part.len) as u8;
            if let Some(left) = previous {
                prev[part.start] = left.start as u8;
                keys[left.start] = key(starting_merge_rank::<V>(piece, left, part), left.start);
            }
            previous = Some(part);
            count += 1;
        }
    }
    let block_of = |keys: &[u32; SHORT_PIECE_BYTES], position: usize| {
        let block = position / KEY_BLOCK * KEY_BLOCK;
        keys[block..block + KEY_BLOCK].iter().copied().min().unwrap_or(NO_KEY)
    };
    let mut block_min = [NO_KEY; BLOCKS];
    for (block, min) in block_min.iter_mut().enumerate() {
        *min = block_of(&keys, block * KEY_BLOCK);
    }
    loop {
        let best = block_min.iter().copied().min().unwrap_or(NO_KEY);
        if best == NO_KEY {
            break;
        }
        let start = (best & (SHORT_PIECE_BYTES as u32 - 1)) as usize;
        let merged = best >> POSITION_BITS;
        let right = next[start] as usize;
        let after = next[right] as usize;
        tokens[start] = merged;
        keys[right] = NO_KEY;
        next[start] = after as u8;
        keys[start] = if after < len {
            prev[after] = start as u8;
            key(merge_rank::<V>(merged, tokens[after]), start)
        } else {
            NO_KEY
        };
        block_min[right / KEY_BLOCK] = block_of(&keys, right);
        block_min[start / KEY_BLOCK] = block_of(&keys, start);
        if start > 0 {
            let before = prev[start] as usize;
            keys[before] = key(merge_rank::<V>(tokens[before], merged), before);
            block_min[before / KEY_BLOCK] = block_of(&keys, before);
        }
        count -= 1;
    }
    // Compact live parts to the front; each part's slot is at or after its output position.
    let mut part = 0;
    for slot in 0..count {
        tokens[slot] = tokens[part];
        part = next[part] as usize;
    }
    count
}

// One slot per byte. Active edges pack rank:18, block offset:4, previous length:8,
// high ID:2. Token length gives the forward link; previous length gives the reverse.
// Removed slots and padding never win against a live merge. The 16-way reduction
// compares offset before metadata, preserving leftmost ties within each block.
const BLOCK: usize = 16;
const END_RANK: u32 = NO_MERGE >> 14;
const POSITION_MASK: u64 = (1 << 46) - 1;

#[inline]
fn edge(rank: u32, pos: usize, previous: usize, id: u32) -> u32 {
    (rank << 14) | ((pos as u32 & 15) << 10) | ((previous as u32) << 2) | (id >> 16)
}

#[inline]
fn part_id(keys: &[u32], low: &[u16], pos: usize) -> u32 {
    ((keys[pos] & 3) << 16) | u32::from(low[pos])
}

// Cache rank above the absolute position where possible. For exceptionally large
// slices retain full positions and compare ranks indirectly. The tree need not be
// balanced, so ties between blocks must compare positions, not child order.
#[inline]
fn block_best(keys: &[u32], block: usize) -> u64 {
    let base = block * BLOCK;
    let lanes = keys[base..].first_chunk::<BLOCK>().unwrap();
    let best = *lanes.iter().min().unwrap();
    let pos = (base + ((best >> 10) & 15) as usize) as u64;
    if keys.len() as u64 > POSITION_MASK { pos } else { (u64::from(best >> 14) << 46) | pos }
}

#[inline]
fn winner(keys: &[u32], a: u64, b: u64) -> u64 {
    if keys.len() as u64 <= POSITION_MASK {
        a.min(b)
    } else if (keys[a as usize] >> 14, a) <= (keys[b as usize] >> 14, b) {
        a
    } else {
        b
    }
}

fn refresh(keys: &[u32], tree: &mut [u64], block: usize) {
    let mut node = tree.len() / 2 + block;
    let mut best = block_best(keys, block);
    // Indirect nodes can keep the same index but change rank.
    while node != 0 {
        if keys.len() as u64 <= POSITION_MASK && tree[node] == best { break; }
        tree[node] = best;
        if node == 1 { break; }
        best = winner(keys, best, tree[node ^ 1]);
        node /= 2;
    }
}

fn merge_long_piece<V: Vocabulary>(piece: &[u8], mut emit: impl FnMut(u32)) {
    const { assert!(V::ORDINARY_ID_END <= END_RANK as usize); }
    if piece.is_empty() { return; }
    let blocks = piece.len().div_ceil(BLOCK);
    let mut low = vec![0u16; piece.len()];
    let mut keys = vec![NO_MERGE; blocks * BLOCK];
    let mut tree = vec![0u64; 2 * blocks];
    let mut parts = starting_parts::<V>(piece).peekable();
    let mut previous = 0;
    while let Some(part) = parts.next() {
        let rank = parts.peek().map_or(NO_MERGE, |&next| starting_merge_rank::<V>(piece, part, next));
        low[part.start] = part.token as u16;
        keys[part.start] = edge(rank, part.start, previous, part.token);
        previous = part.len;
    }
    for block in 0..blocks { tree[blocks + block] = block_best(&keys, block); }
    for node in (1..blocks).rev() { tree[node] = winner(&keys, tree[2 * node], tree[2 * node + 1]); }
    loop {
        let pos = if keys.len() as u64 <= POSITION_MASK { tree[1] & POSITION_MASK } else { tree[1] } as usize;
        let id = keys[pos] >> 14;
        if id == END_RANK { break; }
        let right = pos + ordinary_token_bytes::<V>(part_id(&keys, &low, pos)).len();
        let len = ordinary_token_bytes::<V>(id).len();
        let after = pos + len;
        let prev_len = ((keys[pos] >> 2) & 255) as usize;
        let before = pos - prev_len;
        keys[right] = NO_MERGE;
        let rank = if after < piece.len() {
            // Changing the reverse link alone cannot change a block winner.
            keys[after] = (keys[after] & !(255 << 2)) | ((len as u32) << 2);
            merge_rank::<V>(id, part_id(&keys, &low, after))
        } else { NO_MERGE };
        low[pos] = id as u16;
        keys[pos] = edge(rank, pos, prev_len, id);
        if pos != 0 {
            let rank = merge_rank::<V>(part_id(&keys, &low, before), id);
            keys[before] = (keys[before] & 0x3fff) | (rank << 14);
        }
        if before / BLOCK != pos / BLOCK { refresh(&keys, &mut tree, before / BLOCK); }
        if right / BLOCK != pos / BLOCK { refresh(&keys, &mut tree, right / BLOCK); }
        refresh(&keys, &mut tree, pos / BLOCK);
    }
    let mut pos = 0;
    while pos < piece.len() {
        let id = part_id(&keys, &low, pos);
        emit(id);
        pos += ordinary_token_bytes::<V>(id).len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::O200kBaseVocabulary as O;

    // Deliberately simple oracle: start at bytes, scan every adjacent pair, merge
    // only the first minimum. No premerging, tournament, cache, or windows.
    fn reference<V: Vocabulary>(bytes: &[u8]) -> Vec<u32> {
        let mut ids: Vec<_> = bytes.iter().map(|&b| V::byte_tokens()[b as usize]).collect();
        while let Some((i, rank)) = ids.windows(2).enumerate()
            .map(|(i, p)| (i, merge_rank::<V>(p[0], p[1])))
            .min_by_key(|&(_, rank)| rank)
        {
            if rank == NO_MERGE { break; }
            ids[i] = rank;
            ids.remove(i + 1);
        }
        ids
    }

    fn check_short_misses<V: Vocabulary>() {
        let alphabet = b" abet.!\0\xe4\xb8\x80\xff";
        let mut out = vec![u32::MAX];
        for len in [3, 4] {
            let mut buf = [0; 4];
            let bytes = &mut buf[..len];
            for mut n in 0..alphabet.len().pow(len as u32) {
                for b in &mut *bytes {
                    *b = alphabet[n % alphabet.len()];
                    n /= alphabet.len();
                }
                if token_id_for_bytes::<V>(bytes).is_some() { continue; }
                let expected = reference::<V>(bytes);
                out.truncate(1);
                assert_eq!(merge_miss::<V, false>(bytes, &mut out), expected.len(), "{bytes:?}");
                assert_eq!(out, [u32::MAX]);
                assert_eq!(merge_miss::<V, true>(bytes, &mut out), expected.len(), "{bytes:?}");
                assert_eq!(out[0], u32::MAX);
                assert_eq!(out[1..], expected, "{bytes:?}");
            }
        }
    }

    #[test]
    fn short_misses_match_bytewise_merges() {
        check_short_misses::<O>();
        #[cfg(feature = "cl100k_base")]
        check_short_misses::<crate::tables::Cl100kBaseVocabulary>();
        #[cfg(feature = "r50k_base")]
        check_short_misses::<crate::tables::R50kBaseVocabulary>();
        #[cfg(feature = "p50k_base")]
        check_short_misses::<crate::tables::P50kBaseVocabulary>();
    }

    fn compare<V: Vocabulary>() {
        let mut seed = 137u32;
        for len in [1, 2, 15, 16, 17, 31, 32, 33, 63, 64, 127, 128, 129, 511, 517] {
            for alphabet in [&b"ab"[..], b"  ", b"cdababcd", b"\x00\xff\xe4\xb8\x80"] {
                let bytes: Vec<_> = (0..len).map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    alphabet[(seed >> 8) as usize % alphabet.len()]
                }).collect();
                let mut got = Vec::new();
                merge_long_piece::<V>(&bytes, |id| got.push(id));
                assert_eq!(got, reference::<V>(&bytes));
            }
        }
    }

    #[test]
    fn compact_tree_preserves_leftmost_ties_and_padding() {
        compare::<O>();
        #[cfg(feature = "cl100k_base")]
        compare::<crate::tables::Cl100kBaseVocabulary>();
        #[cfg(feature = "r50k_base")]
        compare::<crate::tables::R50kBaseVocabulary>();
        #[cfg(feature = "p50k_base")]
        compare::<crate::tables::P50kBaseVocabulary>();
    }

    #[test]
    fn periodic_seam_and_false_prefix_preserve_append() {
        for pattern in [" ", "abc", "世界", "Ab3!z", "abcdefghijklmnopq"] {
            let mut bytes = pattern.repeat(9000 / pattern.len()).into_bytes();
            bytes.truncate(bytes.len() - 1);
            let mut expected = vec![42];
            merge_long_piece::<O>(&bytes, |id| expected.push(id));
            let mut actual = vec![42];
            let mut buffers = WindowBuffers::default();
            encode_long_piece::<O>(&bytes, &mut actual, &mut buffers);
            assert_eq!(actual, expected);
            assert_eq!(count_long_piece::<O>(&bytes, &mut buffers), expected.len() - 1);
            *bytes.last_mut().unwrap() = 255;
            assert_eq!(periodic::<O>(&bytes, &mut buffers, Some(&mut actual)), None);
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn same_cache_slot_requires_equal_interiors() {
        let (a, b) = ("abcdmiddleefgh", "abcdmuddleefgh");
        assert_eq!(piece_slot(a.as_bytes()), piece_slot(b.as_bytes()));
        let text = format!("{a}!{b}!").repeat(1000);
        let mut expected = vec![99];
        for p in crate::pieces(&text) { expected.extend(crate::encode_ordinary(p)); }
        let mut out = vec![99];
        crate::encode_ordinary_into(&text, &mut out);
        assert_eq!(out, expected);
        assert_eq!(crate::count_ordinary(&text), out.len() - 1);
        let first = [b'a'; 128];
        let mut second = first;
        second[64] = b'b';
        assert_eq!(window_cache_slot(&first), window_cache_slot(&second));
        let mut data = first.to_vec();
        data.extend_from_slice(&second[16..]);
        let mut ids = Vec::new();
        encode_long_piece::<O>(&data, &mut ids, &mut WindowBuffers::default());
        assert_eq!(ids, reference::<O>(&data));
    }
}
