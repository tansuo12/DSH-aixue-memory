// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 唤醒事件派生：把原始信号转成词项与结构化 [`WakeEvent`]。

use dao_core::ledger::normalize_alias_text;

use crate::types::{ObjectId, RawSignal, WakeEvent};

/// Han 字符判定：复用 T-I12 `dao_core::cold::is_han`（Unicode 17.0
/// `Script=Han` 唯一事实表，21 段 / 103351 码点），本 crate 不另存表。
pub use dao_core::cold::is_han as is_han_char;

/// 是否属于 JS `[\p{L}\p{N}]` 词运行字符。
fn is_word_char(ch: char) -> bool {
    ch.is_alphabetic() || ch.is_numeric()
}

/// 把文本切成小写匹配词项。
///
/// 字母和数字连续运行构成一个词；Han 段长度为 2 及以上时输出相邻双字，
/// 单字 Han 保持一个词。与 `wake-event.ts::termsFromText` 行为一致。
pub fn terms_from_text(text: &str) -> Vec<String> {
    let normalized = normalize_alias_text(text);
    let mut out = Vec::new();
    let mut run = String::new();
    let flush_run = |run: &mut String, out: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let chars: Vec<char> = run.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            let han = is_han_char(chars[index]);
            let start = index;
            while index < chars.len() && is_han_char(chars[index]) == han {
                index += 1;
            }
            let segment = &chars[start..index];
            if !han {
                out.push(segment.iter().collect());
                continue;
            }
            if segment.len() == 1 {
                out.push(segment[0].to_string());
            }
            for pair in segment.windows(2) {
                out.push(pair.iter().collect());
            }
        }
        run.clear();
    };
    for ch in normalized.chars() {
        if is_word_char(ch) {
            run.push(ch);
        } else {
            flush_run(&mut run, &mut out);
        }
    }
    flush_run(&mut run, &mut out);
    out
}

/// 把一个原始信号转成唤醒事件；文本去除首尾空白后为空时不保留 `text`。
pub fn wake_event(signal: RawSignal) -> WakeEvent {
    let terms = terms_from_text(signal.text.as_deref().unwrap_or(""));
    let text = signal
        .text
        .filter(|value| !dao_core::cold::js_trim(value).is_empty());
    WakeEvent {
        channel: signal.channel,
        origin: None,
        object_ids: signal.object_ids.into_iter().map(ObjectId::from).collect(),
        terms,
        text,
        at: signal.at,
    }
}
