// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![cfg(feature = "embedding")]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use dao_memory::*;
use serde_json::{Value, json};

fn read_request(stream: &mut TcpStream) -> (String, String) {
    let mut raw = Vec::new();
    let mut buffer = [0u8; 1024];
    let header_end = loop {
        if let Some(index) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break index + 4;
        }
        let read = stream.read(&mut buffer).expect("read request");
        if read == 0 {
            break raw.len();
        }
        raw.extend_from_slice(&buffer[..read]);
    };
    let head = String::from_utf8_lossy(&raw[..header_end.saturating_sub(4)]).into_owned();
    let content_length = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    let mut body_bytes = raw[header_end..].to_vec();
    while body_bytes.len() < content_length {
        let read = stream.read(&mut buffer).expect("read body");
        if read == 0 {
            break;
        }
        body_bytes.extend_from_slice(&buffer[..read]);
    }
    (
        head,
        String::from_utf8_lossy(&body_bytes[..body_bytes.len().min(content_length)]).into_owned(),
    )
}

fn spawn_server(
    handler: impl FnOnce(String, String) -> Vec<u8> + Send + 'static,
) -> (u16, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let (head, body) = read_request(&mut stream);
        let response = handler(head, body);
        let _ = stream.write_all(&response);
        let _ = stream.flush();
    });
    (port, handle)
}

fn http_response(status_line: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn client_for(port: u16, overrides: Value) -> EmbeddingClient {
    let mut raw = json!({
        "enabled": true,
        "provider": "openai",
        "model": "test-model",
        "baseUrl": format!("http://127.0.0.1:{port}/v1"),
        "apiKey": "env:TEST_KEY",
        "batchSize": 2,
        "dimensions": 2,
        "normalize": false
    });
    if let (Some(base), Some(extra)) = (raw.as_object_mut(), overrides.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
    let env = EmbeddingEnv::new().with("TEST_KEY", "secret");
    let config = resolve_embedding_config(&raw, &env, None, "plugins.dao-memory.embedding")
        .expect("resolved config");
    EmbeddingClient::new(config)
}

#[test]
fn default_transport_posts_over_local_http_and_parses_openai_shape() {
    let (port, server) = spawn_server(|head, body| {
        assert!(head.starts_with("POST /v1/embeddings HTTP/1.1"), "{head}");
        assert!(head.contains("Authorization: Bearer secret") || head.contains("authorization: Bearer secret") || head.contains("authorization: Bearer secret"), "{head}");
        assert!(head.contains("content-type: application/json") || head.contains("Content-Type: application/json"), "{head}");
        let parsed: Value = serde_json::from_str(&body).expect("request json");
        assert_eq!(parsed["model"], "test-model");
        assert_eq!(parsed["input"], json!(["hello"]));
        assert_eq!(parsed["dimensions"], 2);
        let payload = json!({ "data": [{ "index": 0, "embedding": [5, 1] }] });
        http_response("200 OK", &payload.to_string())
    });
    let client = client_for(port, json!({}));
    let vector = client.embed_one("hello", None).expect("embed");
    assert_eq!(vector, vec![5.0, 1.0]);
    server.join().expect("server");
}

#[test]
fn default_transport_decodes_chunked_responses() {
    let (port, server) = spawn_server(|_, _| {
        let first = "{\"data\":[{\"index\":0,";
        let second = "\"embedding\":[5,1]}]}";
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{first}\r\n{:x}\r\n{second}\r\n0\r\n\r\n",
            first.len(),
            second.len()
        )
        .into_bytes()
    });
    let client = client_for(port, json!({}));
    assert_eq!(client.embed_one("hello", None).expect("embed"), vec![5.0, 1.0]);
    server.join().expect("server");
}

#[test]
fn default_transport_reports_http_failure_without_upstream_body() {
    let sentinel = "probe-secret-value";
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = read_request(&mut stream);
            let _ = stream.write_all(&http_response("401 Unauthorized", sentinel));
            let _ = stream.flush();
        }
    });
    let client = client_for(port, json!({ "maxRetries": 0 }));
    let error = client.embed_one("hello", None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::RequestFailed);
    assert_eq!(error.status(), Some(401));
    assert!(error.message().contains("401"));
    assert!(error.message().contains("openai"));
    for rendered in [
        error.message().to_owned(),
        error.to_string(),
        format!("{error:?}"),
        format!("{client:?}"),
    ] {
        assert!(!rendered.contains(sentinel), "leaked body: {rendered}");
    }
    let probe_error = client.probe(None).unwrap_err();
    assert_eq!(probe_error.code(), EmbeddingErrorCode::RequestFailed);
    assert_eq!(probe_error.status(), Some(401));
    for rendered in [
        probe_error.message().to_owned(),
        probe_error.to_string(),
        format!("{probe_error:?}"),
    ] {
        assert!(!rendered.contains(sentinel), "leaked body: {rendered}");
    }
    server.join().expect("server");
}

#[test]
fn disabled_client_makes_zero_connections_from_all_three_entrypoints() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let raw = json!({
        "enabled": false,
        "provider": "openai",
        "model": "test-model",
        "baseUrl": format!("http://127.0.0.1:{port}/v1"),
        "dimensions": 2,
        "normalize": false
    });
    let config = resolve_embedding_config(&raw, &EmbeddingEnv::new(), None, "plugins.dao-memory.embedding")
        .expect("disabled config");
    let client = EmbeddingClient::new(config);
    assert_eq!(
        client.embed(&["hello".to_owned()], None).unwrap_err().code(),
        EmbeddingErrorCode::Disabled
    );
    assert_eq!(
        client.probe(None).unwrap_err().code(),
        EmbeddingErrorCode::Disabled
    );
    assert!(client.list_models(None).expect("empty").is_empty());

    listener.set_nonblocking(true).expect("nonblocking");
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("disabled client opened a connection: {other:?}"),
    }
}

#[test]
fn rejects_oversized_response_headers_at_the_exact_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let _ = read_request(&mut stream);
        let huge = format!(
            "HTTP/1.1 200 OK\r\nX-Fill: {}\r\nContent-Length: 2\r\n\r\n{{}}",
            "a".repeat(66 * 1024)
        );
        let _ = stream.write_all(huge.as_bytes());
        let _ = stream.flush();
    });
    let client = client_for(port, json!({ "maxRetries": 0 }));
    let error = client.embed_one("hello", None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::RequestFailed);
    assert!(error.message().contains("headers are too large"));
    server.join().expect("server");
}

#[test]
fn default_transport_times_out_when_server_never_answers() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buffer = [0u8; 1024];
        let _ = stream.read(&mut buffer);
        thread::sleep(Duration::from_millis(120));
    });
    let client = client_for(port, json!({ "timeoutMs": 20, "maxRetries": 0 }));
    let error = client.embed_one("hello", None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::Timeout);
    server.join().expect("server");
}

#[test]
fn default_transport_validates_urls_and_headers_without_leaking() {
    let transport = dao_memory::embedding_http::HttpTransport::new();
    let invalid_scheme = EmbeddingHttpRequest {
        method: HttpMethod::Post,
        url: "ftp://example.test/v1/embeddings".to_owned(),
        headers: Vec::new(),
        body: Some("{}".to_owned()),
        timeout_ms: 10,
    };
    let error = transport.send(&invalid_scheme).unwrap_err();
    assert_eq!(error.kind, EmbeddingTransportErrorKind::Network);

    let header_injection = EmbeddingHttpRequest {
        method: HttpMethod::Post,
        url: "http://127.0.0.1:1/v1/embeddings".to_owned(),
        headers: vec![("authorization".to_owned(), "Bearer a\r\nX: b".to_owned())],
        body: Some("{}".to_owned()),
        timeout_ms: 10,
    };
    let error = transport.send(&header_injection).unwrap_err();
    assert_eq!(error.kind, EmbeddingTransportErrorKind::Network);
    assert!(!error.message.contains("Bearer"));
}

#[test]
fn default_transport_drops_userinfo_from_error_messages() {
    let (port, server) = spawn_server(|_, _| http_response("400 Bad Request", "nope"));
    let raw = json!({
        "enabled": true,
        "provider": "openai",
        "model": "test-model",
        "baseUrl": format!("http://user:super-secret@127.0.0.1:{port}/v1"),
        "apiKey": "env:TEST_KEY",
        "dimensions": 2,
        "normalize": false,
        "maxRetries": 0
    });
    let env = EmbeddingEnv::new().with("TEST_KEY", "secret");
    let config = resolve_embedding_config(&raw, &env, None, "plugins.dao-memory.embedding").expect("config");
    let client = EmbeddingClient::new(config);
    let error = client.embed_one("hello", None).unwrap_err();
    assert_eq!(error.status(), Some(400));
    assert!(!error.message().contains("super-secret"));
    assert!(!error.message().contains("secret"));
    server.join().expect("server");
}
