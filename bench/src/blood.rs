//! Optional native peer. Transfer the exact same workload and reference output
//! over stdin, outside both timers. No private corpus is written to disk.
use std::io::Write;
use std::process::{Command, Stdio};

use super::{Encoding, Result, allow_lists, env, python_disallowed_special};

fn word(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as u64).to_le_bytes());
}

fn string(out: &mut Vec<u8>, s: &str) {
    word(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

fn tokens(out: &mut Vec<u8>, ids: Vec<u32>) {
    word(out, ids.len());
    for id in ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
}

pub(super) fn compare(encoding: &Encoding, texts: &[String], mode: &str) -> Result<String> {
    let Some(dir) = env::var_os("MAGI_TOKENIZER_BLOOD") else {
        return Ok(String::new());
    };
    let dir = std::path::Path::new(&dir);
    let special = matches!(mode, "special" | "verify-special");
    let mut input = Vec::new();
    word(&mut input, texts.len());
    for text in texts {
        string(&mut input, text);
        if special {
            tokens(&mut input, encoding.tiktoken.encode_with_special_tokens(text));
        } else {
            tokens(&mut input, encoding.tiktoken.encode_ordinary(text));
            for piece in (encoding.pieces)(text) {
                word(&mut input, piece.len());
            }
        }
    }
    if special {
        // Exercise every spelling, including reserved Harmony ids, next to
        // malformed openers and multibyte text. Include the strict success case.
        let mut text = String::from("𐀀<|unknown|>");
        for (name, _) in encoding.special_tokens {
            text.push_str("<|unclosed");
            text.push_str(name);
        }
        string(&mut input, &text);
        let mut lists = allow_lists(encoding);
        lists.push(encoding.special_tokens.iter().map(|pair| pair.0).collect());
        word(&mut input, lists.len());
        for allowed in lists {
            word(&mut input, allowed.len());
            for name in &allowed {
                string(&mut input, name);
            }
            tokens(&mut input, (encoding.encode_allowing_special)(&text, &allowed));
            if let Some(error) = python_disallowed_special(encoding, &text, &allowed) {
                word(&mut input, error.position);
                string(&mut input, error.token);
            } else {
                input.extend_from_slice(&u64::MAX.to_le_bytes());
            }
        }
    }
    let mib = texts.iter().map(String::len).sum::<usize>() as f64 / (1 << 20) as f64;
    let mut columns = String::new();
    if let Some(path) = env::var_os("MAGI_TOKENIZER_BLOOD_BASELINE") {
        let mapped = env::var_os("MAGI_TOKENIZER_BLOOD_BASELINE_MAPPED").is_some();
        let command = if mapped { "bench-mapped" } else { "bench" };
        columns.push_str(&run(path.as_ref(), encoding, mode, &input, mib, command)?);
    }
    let command = if env::var_os("MAGI_TOKENIZER_BLOOD_EMBEDDED").is_some() {
        "bench-embedded"
    } else if env::var_os("MAGI_TOKENIZER_BLOOD_MAPPED").is_some() {
        "bench-mapped"
    } else {
        "bench"
    };
    let exe = dir.join("tokenizer");
    columns.push_str(&run(&exe, encoding, mode, &input, mib, command)?);
    if env::var_os("MAGI_TOKENIZER_BLOOD_BATCH").is_some() && matches!(mode, "ordinary" | "special") {
        if mode == "ordinary" && texts.len() > 1 {
            columns.push_str(&run(&exe, encoding, "parallel", &input, mib, command)?);
        } else {
            columns.push_str("           -           - |");
        }
    }
    if env::var_os("MAGI_TOKENIZER_BLOOD_DOCUMENT").is_some() && matches!(mode, "ordinary" | "special") {
        if mode == "ordinary" && texts.len() == 1 {
            columns.push_str(&run(&exe, encoding, "document", &input, mib, command)?);
        } else {
            columns.push_str("           -           - |");
        }
    }
    Ok(columns)
}

fn run(exe: &std::path::Path, encoding: &Encoding, mode: &str, input: &[u8], mib: f64, command: &str) -> Result<String> {
    let mut child = Command::new(exe)
        .arg(command)
        .arg(exe.with_file_name("tables"))
        .args([encoding.name, mode])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let sent = child.stdin.take().unwrap().write_all(input);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!("{} {}/{mode}: {}", exe.display(), encoding.name, output.status).into());
    }
    sent?;
    if matches!(mode, "verify" | "verify-special" | "verify-fallback") {
        if output.stdout != b"verified\n" {
            return Err(format!("{}: missing Blood verification response", exe.display()).into());
        }
        return Ok(format!("; {} exact", exe.display()));
    }
    if matches!(mode, "check" | "fallback") {
        return Ok(format!("; {} exact", exe.display()));
    }
    let ns = String::from_utf8(output.stdout)?;
    let times = ns.split_whitespace().map(str::parse::<u64>).collect::<std::result::Result<Vec<_>, _>>()?;
    let [count, encode] = times[..] else { return Err("invalid Blood timing".into()) };
    let mib_ns = mib * 1e9;
    Ok(format!(" {:>7.1}MiB/s {:>7.1}MiB/s |", mib_ns / count as f64, mib_ns / encode as f64))
}
