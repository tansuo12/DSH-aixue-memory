// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 轻量同步 sidecar 客户端（供平台适配层/T-I19、独立形态/T-I18 与测试使用）。
//!
//! 支持 Unix socket 直连与 127.0.0.1 TCP 一次性令牌握手；协议帧换行分隔。

use std::io::{BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::net::UnixStream;

use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
use dao_ipc_protocol::PROTOCOL_VERSION;
use serde_json::{Value, json};

use crate::auth::{perform_client_handshake, read_token_file};
use crate::error::SidecarError;

/// 客户端底层流。
pub enum ClientStream {
    #[cfg(unix)]
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl ClientStream {
    pub fn try_clone(&self) -> std::io::Result<Self> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.try_clone().map(Self::Unix),
            Self::Tcp(stream) => stream.try_clone().map(Self::Tcp),
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.set_read_timeout(timeout),
            Self::Tcp(stream) => stream.set_read_timeout(timeout),
        }
    }
}

impl Read for ClientStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.read(buf),
            Self::Tcp(stream) => stream.read(buf),
        }
    }
}

impl Write for ClientStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.write(buf),
            Self::Tcp(stream) => stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(stream) => stream.flush(),
            Self::Tcp(stream) => stream.flush(),
        }
    }
}

/// 完成 TCP 一次性令牌握手的客户端流（`read`/`write` 直接收发 JSON-RPC 帧）。
pub struct TcpClientStream {
    reader: BufReader<ClientStream>,
    writer: ClientStream,
}

impl TcpClientStream {
    /// 连接 `127.0.0.1` 地址并完成一次性令牌握手（含服务端 proof 校验）。
    pub fn connect(address: &str, token: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let stream = ClientStream::Tcp(stream);
        let writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        perform_client_handshake(&mut reader, &mut writer.try_clone()?, token)?;
        reader.get_ref().set_read_timeout(None)?;
        Ok(Self { reader, writer })
    }

    pub fn read_frame(&mut self, max_bytes: usize) -> std::io::Result<Option<Value>> {
        match read_frame(&mut self.reader, max_bytes)? {
            FrameOutcome::Eof => Ok(None),
            FrameOutcome::TooLarge => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "frame too large",
            )),
            FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid frame JSON")),
        }
    }

    pub fn write_frame(&mut self, frame: &Value) -> std::io::Result<()> {
        write_frame(&mut self.writer, frame)
    }
}

/// 同步 sidecar RPC 客户端。
pub struct SidecarClient {
    reader: BufReader<ClientStream>,
    writer: ClientStream,
    next_id: u64,
    max_frame_bytes: usize,
}

impl SidecarClient {
    /// 连接 Unix 文件系统 socket。
    #[cfg(unix)]
    pub fn connect_unix(path: &Path) -> std::io::Result<Self> {
        let stream = UnixStream::connect(path)?;
        let writer = stream.try_clone()?;
        Ok(Self::from_stream(ClientStream::Unix(stream), ClientStream::Unix(writer)))
    }

    /// 连接 127.0.0.1 TCP 并完成一次性令牌握手。
    pub fn connect_tcp(address: &str, token: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let stream = ClientStream::Tcp(stream);
        let writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        perform_client_handshake(&mut reader, &mut writer.try_clone()?, token)?;
        reader.get_ref().set_read_timeout(None)?;
        Ok(Self {
            reader,
            writer,
            next_id: 1,
            max_frame_bytes: 4_194_304,
        })
    }

    /// 通过令牌文件连接 TCP sidecar。
    pub fn connect_tcp_with_token_file(token_file: &Path) -> Result<Self, SidecarError> {
        let token_file = read_token_file(token_file)?;
        Self::connect_tcp(&token_file.address, &token_file.token).map_err(SidecarError::Io)
    }

    #[cfg(unix)]
    fn from_stream(stream: ClientStream, writer: ClientStream) -> Self {
        Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 1,
            max_frame_bytes: 4_194_304,
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
        self.reader.get_ref().set_read_timeout(timeout)
    }

    pub fn set_max_frame_bytes(&mut self, max_bytes: usize) {
        self.max_frame_bytes = max_bytes.max(1);
    }

    /// 发送原始帧。
    pub fn send(&mut self, frame: &Value) -> std::io::Result<()> {
        write_frame(&mut self.writer, frame)
    }

    /// 读取一帧（EOF 返回 `None`）。
    pub fn recv(&mut self) -> std::io::Result<Option<Value>> {
        match read_frame(&mut self.reader, self.max_frame_bytes)? {
            FrameOutcome::Eof => Ok(None),
            FrameOutcome::TooLarge => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "frame too large",
            )),
            FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid frame JSON")),
        }
    }

    /// 发送通知（无响应）。
    pub fn notify(&mut self, method: &str, params: Option<Value>) -> std::io::Result<()> {
        let mut frame = json!({
            "jsonrpc": "2.0",
            "method": method,
        });
        if let Some(params) = params {
            frame["params"] = params;
        }
        self.send(&frame)
    }

    /// 发送请求并等待对应 id 的响应。
    pub fn request(&mut self, method: &str, params: Option<Value>) -> std::io::Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let mut frame = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(params) = params {
            frame["params"] = params;
        }
        self.send(&frame)?;
        loop {
            let Some(response) = self.recv()? else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "connection closed before response",
                ));
            };
            if response.get("id") == Some(&Value::from(id)) {
                return Ok(response);
            }
        }
    }

    /// `initialize` 握手；版本不匹配返回错误响应。
    pub fn initialize(&mut self) -> std::io::Result<Value> {
        self.request(
            "initialize",
            Some(json!({
                "protocolVersion": PROTOCOL_VERSION,
                "clientInfo": { "name": "dao-plugin-sidecar-client", "version": "1" },
            })),
        )
    }

    /// 请求 `shutdown`。
    pub fn shutdown(&mut self) -> std::io::Result<Value> {
        self.request("shutdown", Some(json!({})))
    }
}
