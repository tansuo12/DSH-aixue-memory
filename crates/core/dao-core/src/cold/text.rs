// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! JavaScript-compatible UTF-16 length, slicing, whitespace and folding rules.
//!
//! The TS cold package bounds text and tokens in UTF-16 code units
//! (`String.length`, `String.prototype.slice`), folds control characters,
//! structural markers and Unicode whitespace in one maximal-run pass, and
//! truncates without splitting code points when astral characters exist.
//! These helpers reproduce those rules in safe Rust.

/// JavaScript string length: UTF-16 code units.
pub fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}

/// Longest prefix whose UTF-16 length does not exceed `max_units`.
///
/// A surrogate pair is never split: an astral character that would straddle the
/// boundary is left out. For ASCII and BMP text this is identical to
/// `String.prototype.slice(0, max_units)`.
pub fn utf16_prefix(value: &str, max_units: usize) -> &str {
    if max_units == 0 {
        return "";
    }
    let mut units = 0usize;
    let mut end = 0usize;
    for (index, ch) in value.char_indices() {
        let width = ch.len_utf16();
        if units + width > max_units {
            break;
        }
        units += width;
        end = index + ch.len_utf8();
    }
    &value[..end]
}

/// Slice the first `max_units` UTF-16 code units, never splitting a code point.
pub fn slice_utf16(value: &str, max_units: usize) -> String {
    utf16_prefix(value, max_units).to_owned()
}

/// JavaScript `\s` (including BOM) plus Unicode line terminators.
pub fn is_js_space(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// Characters folded to one space by `documents.ts::FOLDED`.
fn is_folded(ch: char) -> bool {
    matches!(
        ch,
        '\u{0000}'..='\u{0008}'
            | '\u{000E}'..='\u{001F}'
            | '\u{007F}'
            | '<'
            | '>'
            | '['
            | ']'
    ) || is_js_space(ch)
}

/// Trim JavaScript whitespace from both ends.
pub fn js_trim(value: &str) -> &str {
    value.trim_matches(is_js_space)
}

/// Fold control characters, structural markers and whitespace into single
/// spaces, then trim: equivalent to `documents.ts::sanitize`.
pub fn sanitize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_space = false;
    for ch in value.chars() {
        if is_folded(ch) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    js_trim(&out).to_owned()
}

/// Collapse Unicode whitespace runs to one space and trim.
pub fn collapse_whitespace(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_space = false;
    for ch in value.chars() {
        if is_js_space(ch) {
            if !in_space {
                out.push(' ');
                in_space = true;
            }
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    js_trim(&out).to_owned()
}

/// Whether text carries whitespace the evidence path must collapse:
/// leading/trailing whitespace, two adjacent whitespace characters, or any
/// whitespace other than plain U+0020 (`UNNORMALIZED_SPACE` in `evidence.ts`).
pub fn has_unnormalized_space(value: &str) -> bool {
    let mut previous_space = false;
    let mut seen = false;
    for ch in value.chars() {
        let space = is_js_space(ch);
        if !seen && space {
            return true;
        }
        if space && ch != ' ' {
            return true;
        }
        if space && previous_space {
            return true;
        }
        previous_space = space;
        seen = true;
    }
    previous_space
}

/// Format a finite `f64` exactly like ECMAScript `Number::toString` /
/// `JSON.stringify` (shortest round-trip digits; decimal for
/// `1e-6 <= |x| < 1e21`; exponential with an explicit exponent sign otherwise;
/// `-0` renders as `0`).
pub fn js_number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-Infinity".to_owned()
        } else {
            "Infinity".to_owned()
        };
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let negative = value.is_sign_negative();
    let abs = value.abs();
    // Rust's LowerExp uses the shortest round-trip decimal digits; only the
    // threshold/sign formatting differs from ECMAScript.
    let scientific = format!("{abs:e}");
    let Some((mantissa, exponent_text)) = scientific.split_once('e') else {
        return scientific;
    };
    let Ok(exponent) = exponent_text.parse::<i32>() else {
        return scientific;
    };
    let digits: String = mantissa.chars().filter(|ch| *ch != '.').collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let k = digits.len() as i32;
    let n = exponent + 1;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(digits);
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        let split = n as usize;
        out.push_str(&digits[..split]);
        out.push('.');
        out.push_str(&digits[split..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        if k == 1 {
            out.push_str(digits);
        } else {
            out.push_str(&digits[..1]);
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        let e = n - 1;
        if e >= 0 {
            out.push('+');
        } else {
            out.push('-');
        }
        out.push_str(&e.abs().to_string());
    }
    out
}

/// Bound text to `max` Unicode code points with a trailing ellipsis when cut,
/// matching `documents.ts::truncateText` exactly (including the UTF-16 fast
/// check and astral code-point fallback).
pub fn truncate_text(value: &str, max: usize) -> String {
    if utf16_len(value) <= max {
        return value.to_owned();
    }
    let astral = value.chars().any(|ch| (ch as u32) >= 0x1_0000);
    if !astral {
        let keep = max.saturating_sub(1);
        let head = utf16_prefix(value, keep);
        return format!("{head}…");
    }
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= max {
        return value.to_owned();
    }
    let keep = max.saturating_sub(1).min(chars.len());
    let mut out: String = chars[..keep].iter().collect();
    out.push('…');
    out
}
