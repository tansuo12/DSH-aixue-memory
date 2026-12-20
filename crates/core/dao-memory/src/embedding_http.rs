// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 可选 feature `embedding` 的最小同步 HTTP/1.1 + TLS 传输（不引入 tokio）。
//!
//! 设计约束：
//! - 只在启用 feature 时编译与链接；默认构建不产生任何网络能力；
//! - 只支持 `http://` 与 `https://`；TLS 使用 `rustls`（ring provider）与
//!   平台根证书库（`rustls-native-certs`）；
//! - 请求/响应均有界（头部 64 KiB、正文 64 MiB、连接与读写超时），
//!   并把 `Authorization` / `api-key` 等凭据头留在内存，不写日志。

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::embedding::{
    EmbeddingHttpRequest, EmbeddingHttpResponse, EmbeddingTransport, EmbeddingTransportError,
    HttpMethod,
};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

/// 默认 HTTP/TLS 传输实现。
pub struct HttpTransport;

impl HttpTransport {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddingTransport for HttpTransport {
    fn send(
        &self,
        request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
        send(request)
    }
}

struct ParsedUrl {
    tls: bool,
    host: String,
    port: u16,
    host_header: String,
    path: String,
}

fn parse_url(url: &str) -> Result<ParsedUrl, EmbeddingTransportError> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err(EmbeddingTransportError::network("embedding URL is missing a scheme"));
    };
    let tls = match scheme.to_ascii_lowercase().as_str() {
        "http" => false,
        "https" => true,
        _ => {
            return Err(EmbeddingTransportError::network(
                "embedding URL scheme must be http or https",
            ));
        }
    };
    let default_port = if tls { 443 } else { 80 };
    let (authority, path) = match rest.find(|ch| ch == '/' || ch == '?') {
        Some(index) if rest.as_bytes()[index] == b'/' => (&rest[..index], rest[index..].to_owned()),
        Some(index) => (&rest[..index], format!("/{}", &rest[index..])),
        None => (rest, "/".to_owned()),
    };
    let authority = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    if authority.is_empty() {
        return Err(EmbeddingTransportError::network("embedding URL has no host"));
    }
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let Some(end) = bracketed.find(']') else {
            return Err(EmbeddingTransportError::network("embedding URL has an invalid IPv6 host"));
        };
        let host = bracketed[..end].to_owned();
        let remainder = &bracketed[end + 1..];
        let port = if let Some(raw) = remainder.strip_prefix(':') {
            raw.parse::<u16>()
                .map_err(|_| EmbeddingTransportError::network("embedding URL port is invalid"))?
        } else if remainder.is_empty() {
            default_port
        } else {
            return Err(EmbeddingTransportError::network("embedding URL has an invalid host"));
        };
        (host, port)
    } else if let Some((host, raw_port)) = authority.rsplit_once(':')
        && !host.is_empty()
        && !raw_port.is_empty()
        && raw_port.chars().all(|ch| ch.is_ascii_digit())
    {
        (
            host.to_owned(),
            raw_port
                .parse::<u16>()
                .map_err(|_| EmbeddingTransportError::network("embedding URL port is invalid"))?,
        )
    } else {
        (authority.to_owned(), default_port)
    };
    let host_header = if port == default_port {
        if host.contains(':') {
            format!("[{host}]")
        } else {
            host.clone()
        }
    } else if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    Ok(ParsedUrl {
        tls,
        host,
        port,
        host_header,
        path,
    })
}

fn validate_header(name: &str, value: &str) -> Result<(), EmbeddingTransportError> {
    if name.is_empty()
        || name
            .bytes()
            .any(|byte| byte <= 0x20 || byte >= 0x7f || byte == b':')
    {
        return Err(EmbeddingTransportError::network("embedding request header name is invalid"));
    }
    if value.bytes().any(|byte| byte == b'\r' || byte == b'\n' || byte == 0) {
        return Err(EmbeddingTransportError::network("embedding request header value is invalid"));
    }
    Ok(())
}

fn build_request_bytes(
    request: &EmbeddingHttpRequest,
    parsed: &ParsedUrl,
) -> Result<Vec<u8>, EmbeddingTransportError> {
    if parsed.path.bytes().any(|byte| byte <= 0x20 || byte == 0x7f) {
        return Err(EmbeddingTransportError::network("embedding request path is invalid"));
    }
    let method = match request.method {
        HttpMethod::Get => "GET",
        HttpMethod::Post => "POST",
    };
    let mut head = String::new();
    head.push_str(&format!("{method} {} HTTP/1.1\r\n", parsed.path));
    head.push_str(&format!("Host: {}\r\n", parsed.host_header));
    for (name, value) in &request.headers {
        validate_header(name, value)?;
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    let body = request.body.as_deref().unwrap_or("");
    if request.method == HttpMethod::Post {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("Connection: close\r\n\r\n");
    let mut bytes = head.into_bytes();
    bytes.extend_from_slice(body.as_bytes());
    Ok(bytes)
}

fn connect(parsed: &ParsedUrl, timeout: Duration) -> Result<TcpStream, EmbeddingTransportError> {
    let addresses = (parsed.host.as_str(), parsed.port)
        .to_socket_addrs()
        .map_err(|error| EmbeddingTransportError::network(format!("resolve host failed: {error}")))?;
    let deadline = Instant::now() + timeout;
    let mut last_error: Option<std::io::Error> = None;
    for address in addresses {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(EmbeddingTransportError::timeout("connect timed out"));
        }
        match TcpStream::connect_timeout(&address, remaining) {
            Ok(stream) => {
                let _ = stream.set_read_timeout(Some(timeout));
                let _ = stream.set_write_timeout(Some(timeout));
                return Ok(stream);
            }
            Err(error) => last_error = Some(error),
        }
    }
    match last_error {
        Some(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            Err(EmbeddingTransportError::timeout(error.to_string()))
        }
        Some(error) => Err(EmbeddingTransportError::network(error.to_string())),
        None => Err(EmbeddingTransportError::network("no address resolved")),
    }
}

#[allow(deprecated)]
fn tls_config() -> Result<Arc<rustls::ClientConfig>, EmbeddingTransportError> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    let result = CONFIG.get_or_init(|| {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let native = rustls_native_certs::load_native_certs();
        let mut roots = rustls::RootCertStore::empty();
        for certificate in native.certs {
            let _ = roots.add(certificate);
        }
        if roots.is_empty() {
            return Err("no native trust anchors could be loaded".to_owned());
        }
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| error.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Arc::new(config))
    });
    match result {
        Ok(config) => Ok(config.clone()),
        Err(message) => Err(EmbeddingTransportError::network(format!(
            "embedding TLS configuration failed: {message}"
        ))),
    }
}

fn map_io_error(error: std::io::Error) -> EmbeddingTransportError {
    match error.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
            EmbeddingTransportError::timeout(error.to_string())
        }
        _ => EmbeddingTransportError::network(error.to_string()),
    }
}

fn send(request: &EmbeddingHttpRequest) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
    let parsed = parse_url(&request.url)?;
    let request_bytes = build_request_bytes(request, &parsed)?;
    let timeout = Duration::from_millis(request.timeout_ms.max(1) as u64);
    let stream = connect(&parsed, timeout)?;
    if parsed.tls {
        let config = tls_config()?;
        let server_name = rustls::pki_types::ServerName::try_from(parsed.host.clone())
            .map_err(|error| EmbeddingTransportError::network(error.to_string()))?;
        let connection = rustls::ClientConnection::new(config, server_name)
            .map_err(|error| EmbeddingTransportError::network(error.to_string()))?;
        let mut tls = rustls::StreamOwned::new(connection, stream);
        tls.write_all(&request_bytes).map_err(map_io_error)?;
        tls.flush().map_err(map_io_error)?;
        read_response(&mut tls, request.method)
    } else {
        let mut stream = stream;
        stream.write_all(&request_bytes).map_err(map_io_error)?;
        stream.flush().map_err(map_io_error)?;
        read_response(&mut stream, request.method)
    }
}

struct Source<'a, S: Read> {
    buffer: Vec<u8>,
    position: usize,
    stream: &'a mut S,
}

impl<S: Read> Source<'_, S> {
    fn fill(&mut self) -> Result<usize, EmbeddingTransportError> {
        let mut chunk = [0u8; 8192];
        let read = self.stream.read(&mut chunk).map_err(map_io_error)?;
        if read > 0 {
            if self.buffer.len().saturating_sub(self.position) + read > MAX_BODY_BYTES {
                return Err(EmbeddingTransportError::network("embedding response body is too large"));
            }
            self.buffer.extend_from_slice(&chunk[..read]);
        }
        Ok(read)
    }

    fn read_line(&mut self) -> Result<String, EmbeddingTransportError> {
        loop {
            if let Some(relative) = find_subslice(&self.buffer[self.position..], b"\r\n") {
                let end = self.position + relative;
                let line = String::from_utf8_lossy(&self.buffer[self.position..end]).into_owned();
                self.position = end + 2;
                return Ok(line);
            }
            if self.fill()? == 0 {
                return Err(EmbeddingTransportError::network(
                    "connection closed before chunked response completed",
                ));
            }
        }
    }

    fn read_exact_bytes(&mut self, length: usize) -> Result<Vec<u8>, EmbeddingTransportError> {
        let available = self.buffer.len().saturating_sub(self.position);
        if available < length && self.fill_many(length - available)? == 0 {
            return Err(EmbeddingTransportError::network(
                "connection closed before response body completed",
            ));
        }
        if self.buffer.len().saturating_sub(self.position) < length {
            return Err(EmbeddingTransportError::network(
                "connection closed before response body completed",
            ));
        }
        let start = self.position;
        self.position += length;
        Ok(self.buffer[start..start + length].to_vec())
    }

    fn fill_many(&mut self, needed: usize) -> Result<usize, EmbeddingTransportError> {
        let mut total = 0usize;
        while self.buffer.len().saturating_sub(self.position) < needed {
            let read = self.fill()?;
            if read == 0 {
                break;
            }
            total += read;
        }
        Ok(total)
    }

    fn read_to_end(&mut self) -> Result<Vec<u8>, EmbeddingTransportError> {
        while self.fill()? > 0 {}
        let bytes = self.buffer[self.position..].to_vec();
        self.position = self.buffer.len();
        Ok(bytes)
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn read_response<S: Read>(
    stream: &mut S,
    _method: HttpMethod,
) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(index) = find_subslice(&raw, b"\r\n\r\n") {
            break index + 4;
        }
        if raw.len() >= MAX_HEADER_BYTES {
            return Err(EmbeddingTransportError::network("embedding response headers are too large"));
        }
        // 读入长度不超过剩余头部预算，保证 raw 永远不会越过 64 KiB 上限。
        let remaining = MAX_HEADER_BYTES - raw.len();
        let read_len = remaining.min(chunk.len());
        let read = stream
            .read(&mut chunk[..read_len])
            .map_err(map_io_error)?;
        if read == 0 {
            return Err(EmbeddingTransportError::network(
                "connection closed before response headers",
            ));
        }
        raw.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&raw[..header_end - 4]).into_owned();
    let mut lines = head.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| EmbeddingTransportError::network("embedding response has no status line"))?;
    let mut status_parts = status_line.split_whitespace();
    let _protocol = status_parts.next();
    let status: u16 = status_parts
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| EmbeddingTransportError::network("embedding response status is invalid"))?;
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    if status == 204 || status == 304 {
        return Ok(EmbeddingHttpResponse {
            status,
            body: Vec::new(),
        });
    }
    let mut source = Source {
        buffer: raw[header_end..].to_vec(),
        position: 0,
        stream,
    };
    let chunked = headers.iter().any(|(name, value)| {
        name == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked")
    });
    let body = if chunked {
        let mut body = Vec::new();
        loop {
            let line = source.read_line()?;
            let size_text = line.split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size_text, 16).map_err(|_| {
                EmbeddingTransportError::network("embedding response chunk size is invalid")
            })?;
            if size == 0 {
                loop {
                    let trailer = source.read_line()?;
                    if trailer.is_empty() {
                        break;
                    }
                }
                break;
            }
            if body.len().saturating_add(size) > MAX_BODY_BYTES {
                return Err(EmbeddingTransportError::network("embedding response body is too large"));
            }
            let data = source.read_exact_bytes(size)?;
            body.extend_from_slice(&data);
            let terminator = source.read_exact_bytes(2)?;
            if terminator.as_slice() != b"\r\n" {
                return Err(EmbeddingTransportError::network(
                    "embedding response chunk terminator is invalid",
                ));
            }
        }
        body
    } else if let Some(length) = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<usize>().ok())
    {
        if length > MAX_BODY_BYTES {
            return Err(EmbeddingTransportError::network("embedding response body is too large"));
        }
        source.read_exact_bytes(length)?
    } else {
        source.read_to_end()?
    };
    Ok(EmbeddingHttpResponse { status, body })
}
