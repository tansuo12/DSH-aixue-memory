// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Unicode/CJK tokenizer shared by cold documents and cold queries.
//!
//! NFKC-normalized lowercase Latin and digit words, plus CJK unigrams and
//! bigrams. Each token is bounded to 64 UTF-16 code units and the sequence to
//! 512 tokens by default (`dao-memory-cold/src/tokenize.ts`).

use unicode_normalization::UnicodeNormalization;

use super::text::slice_utf16;

/// Hard bound per emitted token, in UTF-16 code units.
pub const MAX_TOKEN_CHARS: usize = 64;
/// Default hard bound on emitted tokens per text.
pub const MAX_TOKENS: usize = 512;

// Unicode Script=Han ranges (Unicode 17.0, 103351 code points, 21 ranges).
// Generated from Node/V8 `\p{Script=Han}` by
// crates/core/dao-core/tests/fixtures/generate-cold-han-ranges.mjs.
const HAN_RANGES: &[(u32, u32)] = &[
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0x16FE2, 0x16FE3),
    (0x16FF0, 0x16FF6),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2B81D),
    (0x2B820, 0x2CEAD),
    (0x2CEB0, 0x2EBE0),
    (0x2EBF0, 0x2EE5D),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A),
    (0x31350, 0x33479),
];

/// Whether one code point belongs to Unicode Script=Han, aligned with the
/// TS reference's `\p{Script=Han}` check (Unicode 17.0 / V8).
pub fn is_han(ch: char) -> bool {
    let code = ch as u32;
    HAN_RANGES
        .iter()
        .any(|&(start, end)| code >= start && code <= end)
}

fn is_ascii_text(text: &str) -> bool {
    text.bytes().all(|byte| byte < 0x80)
}

fn is_ascii_word(code: u8) -> bool {
    code.is_ascii_lowercase() || code.is_ascii_digit()
}

fn push_token(out: &mut Vec<String>, token: &str, max_tokens: usize) {
    if out.len() >= max_tokens {
        return;
    }
    out.push(slice_utf16(token, MAX_TOKEN_CHARS));
}

fn push_ascii(mut text: String, out: &mut Vec<String>, max_tokens: usize) {
    if max_tokens == 0 {
        return;
    }
    text.make_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && out.len() < max_tokens {
        if !is_ascii_word(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_ascii_word(bytes[index]) {
            index += 1;
        }
        push_token(out, &text[start..index], max_tokens);
    }
}

/// Tokenize searchable text into BM25 terms.
///
/// The ASCII fast path is equivalent to the Unicode regex path for pure ASCII
/// input and avoids normalization work.
pub fn tokenize(text: &str, max_tokens: usize) -> Vec<String> {
    let mut out = Vec::new();
    if max_tokens == 0 {
        return out;
    }
    if is_ascii_text(text) {
        push_ascii(text.to_owned(), &mut out, max_tokens);
        return out;
    }
    let normalized: String = text.nfkc().collect::<String>().to_lowercase();
    // Word runs of letters/digits; punctuation and control characters split.
    let mut run = String::new();
    let flush_run = |run: &mut String, out: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let word = std::mem::take(run);
        if word.chars().any(is_han) {
            // CJK: unigrams first, then adjacent bigrams.
            let chars: Vec<char> = word.chars().collect();
            for ch in &chars {
                let mut token = String::new();
                token.push(*ch);
                push_token(out, &token, max_tokens);
            }
            let mut previous: Option<char> = None;
            for ch in &chars {
                if let Some(prev) = previous {
                    let mut token = String::new();
                    token.push(prev);
                    token.push(*ch);
                    push_token(out, &token, max_tokens);
                }
                previous = Some(*ch);
            }
        } else {
            push_token(out, &word, max_tokens);
        }
    };
    for ch in normalized.chars() {
        if ch.is_alphanumeric() {
            run.push(ch);
        } else {
            flush_run(&mut run, &mut out);
            if out.len() >= max_tokens {
                break;
            }
        }
    }
    if out.len() < max_tokens {
        flush_run(&mut run, &mut out);
    }
    if out.len() > max_tokens {
        out.truncate(max_tokens);
    }
    out
}

/// Visit ASCII token ranges with the same rules as [`tokenize`]'s ASCII fast
/// path without allocating one token string per range.
///
/// The truncation ellipsis is accepted as a separator because NFKC folds it to
/// three periods. Returns `false` when the text needs the Unicode path; no
/// range is visited in that case.
pub fn scan_ascii_tokens(
    text: &str,
    max_tokens: usize,
    visit: &mut dyn FnMut(&str, usize, usize),
) -> bool {
    if max_tokens == 0 {
        return true;
    }
    let mut uppercase = false;
    for ch in text.chars() {
        let code = ch as u32;
        if code >= 0x80 && ch != '…' {
            return false;
        }
        if ch.is_ascii_uppercase() {
            uppercase = true;
        }
    }
    let lowered;
    let source: &str = if uppercase {
        lowered = text.to_ascii_lowercase();
        &lowered
    } else {
        text
    };
    let bytes = source.as_bytes();
    let mut visited = 0usize;
    let mut index = 0usize;
    while index < bytes.len() && visited < max_tokens {
        if !is_ascii_word(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_ascii_word(bytes[index]) {
            index += 1;
        }
        // Ellipsis is three UTF-8 bytes but `is_ascii_word` only matches single
        // ASCII bytes; non-ASCII separator bytes take the skip branch above.
        let end = index.min(start + MAX_TOKEN_CHARS);
        visit(source, start, end);
        visited += 1;
    }
    true
}
