// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 127.0.0.1 回环 TCP 的一次性令牌握手（带 nonce 与 HMAC proof）。
//!
//! 握手帧为换行分隔 JSON：
//! 客户端 → `{"type":"dao-sidecar-handshake","token":"<64hex>","nonce":"<client nonce>"}`
//! 服务端 → `{"type":"dao-sidecar-handshake-result","ok":true,"nonce":"<server nonce>","proof":"<hex>"}`
//! 成功一次后令牌立即作废；缺失/错误/重放令牌均返回 `ok:false` 并断开连接。
//! 该层只复用本机回环传输；威胁模型见 `docs/rust-rewrite/sidecar-ipc.md`。

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
use dao_ipc_protocol::{constant_time_eq, hex_encode, hmac_sha256, random_hex_token};
use serde_json::{Value, json};

use crate::error::SidecarError;
use crate::transport::ServerStream;

pub const HANDSHAKE_TYPE: &str = "dao-sidecar-handshake";
pub const HANDSHAKE_RESULT_TYPE: &str = "dao-sidecar-handshake-result";
pub const HANDSHAKE_MAX_FRAME_BYTES: usize = 4096;
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const HANDSHAKE_DOMAIN: &str = "dao-sidecar-handshake";

/// 令牌文件内容（`0600`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenFile {
    pub token: String,
    pub address: String,
    pub protocol_version: Option<String>,
}

/// 读取并解析令牌文件；错误不包含私有路径。
pub fn read_token_file(path: &Path) -> Result<TokenFile, SidecarError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| SidecarError::runtime(format!("read token file failed: {}", error.kind())))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|_| SidecarError::runtime("token file is not valid JSON"))?;
    let Some(object) = value.as_object() else {
        return Err(SidecarError::runtime("token file must be a JSON object"));
    };
    let token = object
        .get("token")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| SidecarError::runtime("token file missing token"))?
        .to_owned();
    let address = object
        .get("address")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| SidecarError::runtime("token file missing address"))?
        .to_owned();
    let protocol_version = object
        .get("protocolVersion")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(TokenFile {
        token,
        address,
        protocol_version,
    })
}

fn valid_nonce(nonce: &str) -> bool {
    (8..=128).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// 计算服务端握手 proof（客户端可据此确认服务端持有同一令牌）。
pub fn handshake_proof(token: &str, client_nonce: &str, server_nonce: &str) -> String {
    let message = format!("{HANDSHAKE_DOMAIN}:{client_nonce}:{server_nonce}");
    hex_encode(&hmac_sha256(token.as_bytes(), message.as_bytes()))
}

/// TCP 一次性令牌门禁。
#[derive(Debug)]
pub struct TcpAuthGate {
    token: String,
    consumed: Mutex<bool>,
}

impl TcpAuthGate {
    pub fn with_token(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            consumed: Mutex::new(false),
        }
    }

    pub fn from_random() -> io::Result<Self> {
        Ok(Self::with_token(random_hex_token()?))
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn is_consumed(&self) -> bool {
        *self.consumed.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 握手失败原因（对客户端只回固定短语，不回显令牌）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthFailure {
    pub reason: &'static str,
}

impl AuthFailure {
    const fn invalid() -> Self {
        Self {
            reason: "authentication failed",
        }
    }

    const fn replay() -> Self {
        Self {
            reason: "token already used",
        }
    }

    const fn malformed() -> Self {
        Self {
            reason: "invalid handshake",
        }
    }

    const fn random_unavailable() -> Self {
        Self {
            reason: "authentication failed",
        }
    }
}

fn send_handshake_failure(reader: &mut BufReader<ServerStream>, failure: AuthFailure) {
    let payload = json!({
        "type": HANDSHAKE_RESULT_TYPE,
        "ok": false,
        "error": failure.reason,
    });
    let _ = write_frame(reader.get_mut(), &payload);
}

/// 服务端握手：必须在处理任何 JSON-RPC 帧之前调用；成功后令牌作废。
///
/// 服务端 nonce 必须来自系统随机源；任何随机源失败都拒绝握手（fail-closed），
/// 不使用零值/常量回退，也不消耗令牌。
pub fn perform_server_handshake(
    gate: &TcpAuthGate,
    reader: &mut BufReader<ServerStream>,
) -> Result<(), AuthFailure> {
    perform_server_handshake_with(gate, reader, || {
        dao_ipc_protocol::system_random_bytes::<16>().map(|bytes| hex_encode(&bytes))
    })
}

fn perform_server_handshake_with<F>(
    gate: &TcpAuthGate,
    reader: &mut BufReader<ServerStream>,
    server_nonce_source: F,
) -> Result<(), AuthFailure>
where
    F: FnOnce() -> io::Result<String>,
{
    let _ = reader.get_ref().set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    let frame = match read_frame(reader, HANDSHAKE_MAX_FRAME_BYTES) {
        Ok(FrameOutcome::Line(bytes)) => bytes,
        _ => {
            let failure = AuthFailure::malformed();
            send_handshake_failure(reader, failure);
            return Err(failure);
        }
    };
    let value: Value = match serde_json::from_slice(&frame) {
        Ok(value) => value,
        Err(_) => {
            let failure = AuthFailure::malformed();
            send_handshake_failure(reader, failure);
            return Err(failure);
        }
    };
    let Some(object) = value.as_object() else {
        let failure = AuthFailure::malformed();
        send_handshake_failure(reader, failure);
        return Err(failure);
    };
    if object.get("type").and_then(Value::as_str) != Some(HANDSHAKE_TYPE) {
        let failure = AuthFailure::malformed();
        send_handshake_failure(reader, failure);
        return Err(failure);
    }
    let Some(token) = object.get("token").and_then(Value::as_str) else {
        let failure = AuthFailure::invalid();
        send_handshake_failure(reader, failure);
        return Err(failure);
    };
    let Some(client_nonce) = object.get("nonce").and_then(Value::as_str) else {
        let failure = AuthFailure::malformed();
        send_handshake_failure(reader, failure);
        return Err(failure);
    };
    if !valid_nonce(client_nonce) {
        let failure = AuthFailure::malformed();
        send_handshake_failure(reader, failure);
        return Err(failure);
    }
    if !constant_time_eq(token.as_bytes(), gate.token.as_bytes()) {
        let failure = AuthFailure::invalid();
        send_handshake_failure(reader, failure);
        return Err(failure);
    }
    // 先生成服务端 nonce；随机源失败时 fail-closed，不消耗令牌。
    let server_nonce = match server_nonce_source() {
        Ok(nonce) if nonce.len() == 32 && nonce.bytes().all(|byte| byte.is_ascii_hexdigit()) => nonce,
        _ => {
            let failure = AuthFailure::random_unavailable();
            send_handshake_failure(reader, failure);
            return Err(failure);
        }
    };
    {
        let mut consumed = gate
            .consumed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *consumed {
            drop(consumed);
            let failure = AuthFailure::replay();
            send_handshake_failure(reader, failure);
            return Err(failure);
        }
        *consumed = true;
    }
    let proof = handshake_proof(&gate.token, client_nonce, &server_nonce);
    let response = json!({
        "type": HANDSHAKE_RESULT_TYPE,
        "ok": true,
        "nonce": server_nonce,
        "proof": proof,
    });
    if write_frame(reader.get_mut(), &response).is_err() {
        return Err(AuthFailure::malformed());
    }
    let _ = reader.get_ref().set_read_timeout(None);
    Ok(())
}

/// 客户端握手结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientHandshake {
    pub server_nonce: String,
}

fn read_handshake_result<R: BufRead>(reader: &mut R) -> io::Result<Value> {
    match read_frame(reader, HANDSHAKE_MAX_FRAME_BYTES)? {
        FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid handshake response")),
        FrameOutcome::Eof => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "handshake response missing",
        )),
        FrameOutcome::TooLarge => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "handshake response too large",
        )),
    }
}

/// 客户端握手：发送一次性令牌与 nonce，校验服务端 proof。
pub fn perform_client_handshake<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    token: &str,
) -> io::Result<ClientHandshake> {
    let client_nonce = random_hex_token()?[..32].to_owned();
    let request = json!({
        "type": HANDSHAKE_TYPE,
        "token": token,
        "nonce": client_nonce,
    });
    write_frame(writer, &request)?;
    let response = read_handshake_result(reader)?;
    if response.get("type").and_then(Value::as_str) != Some(HANDSHAKE_RESULT_TYPE) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected handshake response type",
        ));
    }
    if response.get("ok").and_then(Value::as_bool) != Some(true) {
        let reason = response
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("authentication failed");
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, reason.to_owned()));
    }
    let server_nonce = response
        .get("nonce")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing server nonce"))?
        .to_owned();
    let proof = response
        .get("proof")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing handshake proof"))?;
    let expected = handshake_proof(token, &client_nonce, &server_nonce);
    if !constant_time_eq(proof.as_bytes(), expected.as_bytes()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "invalid handshake proof",
        ));
    }
    Ok(ClientHandshake { server_nonce })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonce_validation_is_bounded() {
        assert!(valid_nonce("0123456789abcdef"));
        assert!(!valid_nonce("short"));
        assert!(!valid_nonce(&"a".repeat(129)));
        assert!(!valid_nonce("has space in it"));
    }

    #[cfg(unix)]
    #[test]
    fn handshake_fails_closed_when_random_source_fails() {
        use std::os::unix::net::UnixStream;

        let token = "a".repeat(64);
        let gate = TcpAuthGate::with_token(token.clone());
        let (server_stream, client_stream) = UnixStream::pair().unwrap();
        let server = ServerStream::Unix(server_stream);
        let mut server_reader = BufReader::new(server);
        let mut client_writer = client_stream.try_clone().unwrap();
        let mut client_reader = BufReader::new(client_stream);
        write_frame(
            &mut client_writer,
            &json!({
                "type": HANDSHAKE_TYPE,
                "token": token,
                "nonce": "0123456789abcdef",
            }),
        )
        .unwrap();
        let result = perform_server_handshake_with(&gate, &mut server_reader, || {
            Err(io::Error::other("injected random failure"))
        });
        assert_eq!(result.unwrap_err().reason, "authentication failed");
        assert!(!gate.is_consumed(), "failed handshake must not consume token");
        let response = match read_frame(&mut client_reader, 4096).unwrap() {
            FrameOutcome::Line(bytes) => serde_json::from_slice::<Value>(&bytes).unwrap(),
            other => panic!("unexpected frame: {other:?}"),
        };
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "authentication failed");
        assert!(response.get("proof").is_none());

        // A working random source can still complete the handshake afterwards.
        let (server_stream, client_stream) = UnixStream::pair().unwrap();
        let server = ServerStream::Unix(server_stream);
        let mut server_reader = BufReader::new(server);
        let mut client_writer = client_stream.try_clone().unwrap();
        let mut client_reader = BufReader::new(client_stream);
        write_frame(
            &mut client_writer,
            &json!({
                "type": HANDSHAKE_TYPE,
                "token": gate.token(),
                "nonce": "0123456789abcdef",
            }),
        )
        .unwrap();
        perform_server_handshake(&gate, &mut server_reader).unwrap();
        assert!(gate.is_consumed());
        let response = match read_frame(&mut client_reader, 4096).unwrap() {
            FrameOutcome::Line(bytes) => serde_json::from_slice::<Value>(&bytes).unwrap(),
            other => panic!("unexpected frame: {other:?}"),
        };
        assert_eq!(response["ok"], true);
        assert_eq!(response["nonce"].as_str().unwrap().len(), 32);
    }

    #[test]
    fn proof_differs_per_nonce_and_token() {
        let a = handshake_proof("token-a", "client-1", "server-1");
        let b = handshake_proof("token-a", "client-2", "server-1");
        let c = handshake_proof("token-b", "client-1", "server-1");
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 64);
    }
}
