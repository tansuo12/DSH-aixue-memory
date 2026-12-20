// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 换行分隔 JSON-RPC 帧的有界读写。
//!
//! 支持半包（跨多次读）与粘包（一次读含多帧）；`\r\n` 与 `\n` 均接受；
//! 单帧超过上限返回 `FrameOutcome::TooLarge` 并丢弃到下一个换行，不无界累积。

use std::io::{self, BufRead, Write};

use serde_json::Value;

/// 默认单帧上限（1 MiB）。
pub const DEFAULT_MAX_FRAME_BYTES: usize = 1_048_576;

/// 一次帧读取结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameOutcome {
    /// 输入 EOF（无更多帧）。
    Eof,
    /// 帧超过字节上限；已丢弃该帧剩余部分到换行（或 EOF）。
    TooLarge,
    /// 一帧原始字节（已去除行尾 `\r`，不含 `\n`）。
    Line(Vec<u8>),
}

fn drain_until_newline<R: BufRead>(reader: &mut R) -> io::Result<()> {
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(());
        }
        let length = available.len();
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            reader.consume(position + 1);
            return Ok(());
        }
        reader.consume(length);
    }
}

/// 读取一帧（有界、换行分隔）。
pub fn read_frame<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<FrameOutcome> {
    let max_bytes = max_bytes.max(1);
    let mut buffer = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buffer.is_empty() {
                return Ok(FrameOutcome::Eof);
            }
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(FrameOutcome::Line(buffer));
        }
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            if buffer.len().saturating_add(position) > max_bytes {
                reader.consume(position + 1);
                return Ok(FrameOutcome::TooLarge);
            }
            buffer.extend_from_slice(&available[..position]);
            reader.consume(position + 1);
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(FrameOutcome::Line(buffer));
        }
        let length = available.len();
        if buffer.len().saturating_add(length) > max_bytes {
            reader.consume(length);
            drain_until_newline(reader)?;
            return Ok(FrameOutcome::TooLarge);
        }
        buffer.extend_from_slice(available);
        reader.consume(length);
    }
}

/// 编码一帧（JSON + `\n`）。
pub fn encode_frame(frame: &Value) -> io::Result<Vec<u8>> {
    let mut encoded = serde_json::to_vec(frame).map_err(io::Error::other)?;
    encoded.push(b'\n');
    Ok(encoded)
}

/// 写出一帧并 flush。
pub fn write_frame<W: Write>(writer: &mut W, frame: &Value) -> io::Result<()> {
    let encoded = encode_frame(frame)?;
    writer.write_all(&encoded)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Cursor, Read};

    struct ChunkReader {
        chunks: Vec<Vec<u8>>,
        index: usize,
    }

    impl Read for ChunkReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.index >= self.chunks.len() {
                return Ok(0);
            }
            let chunk = &self.chunks[self.index];
            let count = chunk.len().min(buf.len());
            buf[..count].copy_from_slice(&chunk[..count]);
            if count == chunk.len() {
                self.index += 1;
            } else {
                self.chunks[self.index] = chunk[count..].to_vec();
            }
            Ok(count)
        }
    }

    #[test]
    fn half_and_sticky_packets_are_reassembled() {
        let mut reader = std::io::BufReader::new(ChunkReader {
            chunks: vec![
                b"{\"id\":1".to_vec(),
                b",\"m\":\"a\"}\n{\"id\":2,\"m\":\"b\"}\n".to_vec(),
                b"{\"id\":3}\r\n".to_vec(),
            ],
            index: 0,
        });
        assert_eq!(
            read_frame(&mut reader, 1024).unwrap(),
            FrameOutcome::Line(br#"{"id":1,"m":"a"}"#.to_vec())
        );
        assert_eq!(
            read_frame(&mut reader, 1024).unwrap(),
            FrameOutcome::Line(br#"{"id":2,"m":"b"}"#.to_vec())
        );
        assert_eq!(
            read_frame(&mut reader, 1024).unwrap(),
            FrameOutcome::Line(br#"{"id":3}"#.to_vec())
        );
        assert_eq!(read_frame(&mut reader, 1024).unwrap(), FrameOutcome::Eof);
    }

    #[test]
    fn partial_frame_at_eof_is_returned_or_ignored() {
        let mut reader = Cursor::new(b"{\"id\":1}".to_vec());
        assert_eq!(
            read_frame(&mut reader, 1024).unwrap(),
            FrameOutcome::Line(br#"{"id":1}"#.to_vec())
        );
        let mut empty = Cursor::new(Vec::new());
        assert_eq!(read_frame(&mut empty, 1024).unwrap(), FrameOutcome::Eof);
    }

    #[test]
    fn oversized_frame_is_rejected_and_remaining_frames_recover() {
        let mut input = Vec::new();
        input.extend_from_slice(&vec![b'x'; 40]);
        input.extend_from_slice(b"\n{\"id\":2}\n");
        let mut reader = Cursor::new(input);
        assert_eq!(
            read_frame(&mut reader, 16).unwrap(),
            FrameOutcome::TooLarge
        );
        assert_eq!(
            read_frame(&mut reader, 16).unwrap(),
            FrameOutcome::Line(br#"{"id":2}"#.to_vec())
        );
    }

    #[test]
    fn write_frame_roundtrips_newline_delimited_json() {
        let mut output = Vec::new();
        write_frame(&mut output, &json!({"jsonrpc":"2.0","id":7})).unwrap();
        assert!(output.ends_with(b"\n"));
        let mut reader = Cursor::new(output);
        let FrameOutcome::Line(line) = read_frame(&mut reader, 1024).unwrap() else {
            panic!("expected line");
        };
        let value: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(value["id"], 7);
    }
}
