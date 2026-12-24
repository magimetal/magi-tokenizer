//! Ordinary text only: specials can cross otherwise valid scanner boundaries.
use std::thread;

const MIN_BYTES: usize = 64 * 1024;

fn width(bytes: usize) -> usize {
    if bytes < 2 * MIN_BYTES { return 1; }
    thread::available_parallelism().map_or(1, usize::from).min(8).min(bytes / MIN_BYTES)
}

// Preserve order by joining in submission order. Keep the caller busy too. If a thread
// cannot be created, evaluate that job on the caller rather than losing any input.
fn ordered<T: Sync, R: Send>(jobs: &[T], run: impl Fn(&T) -> R + Sync) -> Vec<R> {
    thread::scope(|scope| {
        let mut pending = Vec::with_capacity(jobs.len());
        let (last, rest) = jobs.split_last().unwrap();
        for job in rest {
            let run = &run;
            pending.push(thread::Builder::new().spawn_scoped(scope, move || run(job)));
        }
        let tail = run(last);
        let mut results = Vec::with_capacity(jobs.len());
        for (job, handle) in rest.iter().zip(pending) {
            results.push(match handle {
                Ok(handle) => handle.join().unwrap_or_else(|err| std::panic::resume_unwind(err)),
                Err(_) => run(job),
            });
        }
        results.push(tail);
        results
    })
}

pub(super) fn batch<R: Send>(texts: &[&str], apply: fn(&str) -> R) -> Vec<R> {
    let bytes = texts.iter().fold(0usize, |n, s| n.saturating_add(s.len()));
    let workers = width(bytes).min(texts.len());
    let process = |chunk: &[&str]| chunk.iter().map(|s| apply(s)).collect::<Vec<_>>();
    if workers < 2 { return process(texts); }
    let chunks: Vec<_> = texts.chunks(texts.len().div_ceil(workers)).collect();
    ordered(&chunks, |chunk| process(chunk)).into_iter().flatten().collect()
}

// Start a new slice at a space after ASCII non-whitespace, a newline following
// a letter or digit, or a comma following a digit. In all three patterns these
// start new pieces; do not cut inside whitespace or between punctuation and LF.
fn spans(text: &str, workers: usize) -> Vec<&str> {
    if workers < 2 { return Vec::new(); }
    let bytes = text.as_bytes();
    let mut spans = Vec::with_capacity(workers);
    let mut start = 0;
    let step = text.len() / workers;
    for i in 1..workers {
        let target = i * step;
        let cut = (target..target + 1024).find(|&p| match bytes[p] {
            b' ' => bytes[p - 1].is_ascii_graphic(),
            b'\n' => bytes[p - 1].is_ascii_alphanumeric(),
            b',' => bytes[p - 1].is_ascii_digit(),
            _ => false,
        });
        if let Some(end) = cut {
            spans.push(&text[start..end]);
            start = end;
        }
    }
    if start != 0 { spans.push(&text[start..]); }
    spans
}

pub(super) fn encode(text: &str, apply: fn(&str) -> Vec<u32>) -> Vec<u32> {
    let parts = spans(text, width(text.len()));
    if parts.is_empty() { return apply(text); }
    let chunks = ordered(&parts, |part| apply(part));
    let mut tokens = Vec::with_capacity(chunks.iter().map(Vec::len).sum());
    for chunk in chunks { tokens.extend(chunk); }
    tokens
}

pub(super) fn count(text: &str, apply: fn(&str) -> usize) -> usize {
    let parts = spans(text, width(text.len()));
    if parts.is_empty() { return apply(text); }
    ordered(&parts, |part| apply(part)).into_iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_and_document_match_serial() {
        let text = "a1,2,Ⅲ\r\n  hello's!\n🌏 世ß́ １２３4	...  <|endoftext|>\n".repeat(6300);
        let digits = "abc123456789,".repeat(25000);
        let dense = "世界".repeat(60000);
        assert!(spans(&dense, 4).is_empty());
        let docs = ["", "a", &text, "🦀", &dense, &digits, "", "end"];
        macro_rules! check {
            ($module:ident) => {{
                use crate::$module as m;
                let ids: Vec<_> = docs.iter().map(|x| m::encode_ordinary(x)).collect();
                let counts: Vec<_> = ids.iter().map(Vec::len).collect();
                assert_eq!(m::count_ordinary_batch(&docs), counts);
                assert_eq!(m::encode_ordinary_batch(&docs), ids);
                assert!(m::encode_ordinary_batch(&[]).is_empty());
                for i in [0, 1, 2, 4, 5] {
                    assert_eq!(m::count_ordinary_parallel(docs[i]), counts[i]);
                    assert_eq!(m::encode_ordinary_parallel(docs[i]), ids[i]);
                }
                for doc in [&text, &digits] {
                    let cuts = spans(doc, 4);
                    assert_eq!(cuts.len(), 4);
                    assert!(cuts.iter().flat_map(|s| m::pieces(s)).eq(m::pieces(doc)));
                }
                for n in 0..40 {
                    let s = format!("{}१२3a{}中Á'ſ", "9".repeat(n), "a".repeat(n));
                    let expected: Vec<_> = m::pieces(&s).flat_map(m::encode_ordinary).collect();
                    assert_eq!(m::encode_ordinary(&s), expected);
                    assert_eq!(m::count_ordinary(&s), expected.len());
                }
            }};
        }
        check!(o200k_base);
        check!(o200k_harmony);
        #[cfg(feature = "cl100k_base")]
        check!(cl100k_base);
        #[cfg(feature = "r50k_base")]
        check!(r50k_base);
        #[cfg(feature = "p50k_base")]
        {
            check!(p50k_base);
            check!(p50k_edit);
        }
    }
}
