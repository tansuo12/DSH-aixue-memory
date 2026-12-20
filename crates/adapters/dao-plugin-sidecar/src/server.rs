// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! sidecar 服务循环：多连接 I/O、有界队列背压、单核心线程串行执行、
//! 请求超时、取消、脏帧断连、优雅关停与 TCP 一次性令牌握手。
//!
//! 记忆核心的 trait 对象（`ToolStore` 等）不要求 `Send`，因此业务处理器只在
//! `serve` 调用线程上运行（单核心线程、与单写者语义一致）；连接读写线程只
//! 传递可 `Send` 的 JSON 帧与响应通道，不触碰核心状态。

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dao_ipc_protocol::error::RpcError;
use dao_ipc_protocol::frame::{FrameOutcome, encode_frame, read_frame, write_frame};
use dao_ipc_protocol::jsonrpc::{
    ParsedMessage, error_response, is_fatal_request_error, parse_message, result_response,
};
use dao_ipc_protocol::{PROTOCOL_VERSION, negotiate_protocol_version};
use serde_json::{Value, json};

use crate::auth::{TcpAuthGate, perform_server_handshake};
use crate::error::SidecarError;
use crate::service::{CallContext, SidecarMetrics, SidecarService};
use crate::transport::{BoundListener, ServerStream};

/// 取消令牌（`$/cancelRequest` 或断连触发）。
pub type CancelToken = Arc<AtomicBool>;

/// 服务控制信号（供 stdin EOF / 父进程监控 / 测试调用）。
#[derive(Debug, Clone, Default)]
pub struct ServerControl {
    shutdown: Arc<AtomicBool>,
}

impl ServerControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }
}

/// 传给处理器的请求。
#[derive(Debug, Clone)]
pub struct RpcRequest {
    pub id: Value,
    pub method: String,
    pub params: Option<Value>,
    pub protocol_version: Option<String>,
    pub timeout_ms: Option<u64>,
    pub connection_id: u64,
}

/// 处理器结果。
pub enum HandlerOutcome {
    Response(Result<Value, RpcError>),
    Shutdown(Result<Value, RpcError>),
}

/// 业务处理器接口（仅在 `serve` 调用线程运行，不要求 Send）。
pub trait RequestHandler {
    fn handle(&mut self, request: RpcRequest, cancel: &CancelToken) -> HandlerOutcome;
}

/// 默认处理器：装配 `SidecarService` 并维护每连接 `initialize` 状态。
pub struct MemoryHandler {
    service: SidecarService,
    initialized: HashMap<u64, bool>,
}

impl MemoryHandler {
    pub fn new(service: SidecarService) -> Self {
        Self {
            service,
            initialized: HashMap::new(),
        }
    }

    pub fn service(&self) -> &SidecarService {
        &self.service
    }

    pub fn service_mut(&mut self) -> &mut SidecarService {
        &mut self.service
    }

    pub fn initialized_connections(&self) -> usize {
        self.initialized.values().filter(|value| **value).count()
    }

    fn handle_initialize(
        &mut self,
        request: &RpcRequest,
    ) -> Result<Value, RpcError> {
        let object = match request.params.as_ref() {
            Some(Value::Object(map)) => map.clone(),
            Some(Value::Null) | None => {
                return Err(RpcError::invalid_params(
                    "initialize requires params.protocolVersion",
                ));
            }
            Some(_) => {
                return Err(RpcError::invalid_params("params must be a JSON object"));
            }
        };
        let Some(requested) = object.get("protocolVersion").and_then(Value::as_str) else {
            return Err(RpcError::invalid_params(
                "initialize requires params.protocolVersion",
            ));
        };
        if negotiate_protocol_version(requested).is_none() {
            return Err(RpcError::unsupported_protocol_version());
        }
        if self
            .initialized
            .get(&request.connection_id)
            .copied()
            .unwrap_or(false)
        {
            return Err(RpcError::invalid_request("Server already initialized"));
        }
        self.initialized.insert(request.connection_id, true);
        Ok(self.service.initialize_result())
    }
}

impl RequestHandler for MemoryHandler {
    fn handle(&mut self, request: RpcRequest, cancel: &CancelToken) -> HandlerOutcome {
        if let Some(version) = &request.protocol_version
            && version != PROTOCOL_VERSION
        {
            return HandlerOutcome::Response(Err(RpcError::unsupported_protocol_version()));
        }
        if request.method == "initialize" {
            return HandlerOutcome::Response(self.handle_initialize(&request));
        }
        if request.method == "ping" {
            return HandlerOutcome::Response(Ok(json!({
                "pong": true,
                "protocolVersion": PROTOCOL_VERSION,
            })));
        }
        let initialized = self
            .initialized
            .get(&request.connection_id)
            .copied()
            .unwrap_or(false);
        if !initialized {
            return HandlerOutcome::Response(Err(RpcError::not_initialized()));
        }
        if request.method == "shutdown" {
            if let Some(Value::Object(_)) | None | Some(Value::Null) = request.params.as_ref() {
                return HandlerOutcome::Shutdown(Ok(json!({ "ok": true })));
            }
            return HandlerOutcome::Response(Err(RpcError::invalid_params(
                "params must be a JSON object",
            )));
        }
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let ctx = CallContext {
            cancelled: cancel,
            now_ms,
        };
        let outcome = self
            .service
            .dispatch(&request.method, request.params.as_ref(), &ctx);
        HandlerOutcome::Response(outcome)
    }
}

/// 服务循环选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerOptions {
    pub queue_capacity: usize,
    pub max_connections: usize,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub default_timeout_ms: u64,
    pub graceful_timeout_ms: u64,
    pub idle_timeout_ms: Option<u64>,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            queue_capacity: 64,
            max_connections: 16,
            max_request_bytes: 1_048_576,
            max_response_bytes: 4_194_304,
            default_timeout_ms: 30_000,
            graceful_timeout_ms: 5_000,
            idle_timeout_ms: None,
        }
    }
}

#[derive(Debug, Clone)]
struct ResponseMsg {
    frame: Value,
    ack: Option<Sender<()>>,
}

struct Job {
    request: RpcRequest,
    writer_tx: Sender<ResponseMsg>,
    cancel: CancelToken,
    deadline: Instant,
}

#[derive(Default)]
struct CancelRegistry {
    inner: Mutex<HashMap<u64, HashMap<String, CancelToken>>>,
}

fn cancel_key(id: &Value) -> String {
    serde_json::to_string(id).unwrap_or_else(|_| "null".to_owned())
}

impl CancelRegistry {
    fn register(&self, connection_id: u64, key: String, token: CancelToken) {
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.entry(connection_id).or_default().insert(key, token);
    }

    fn unregister(&self, connection_id: u64, key: &str) {
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entries) = map.get_mut(&connection_id) {
            entries.remove(key);
            if entries.is_empty() {
                map.remove(&connection_id);
            }
        }
    }

    fn cancel(&self, connection_id: u64, key: &str) -> bool {
        let map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entries) = map.get(&connection_id)
            && let Some(token) = entries.get(key)
        {
            token.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }

    fn cancel_connection(&self, connection_id: u64) {
        let mut map = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entries) = map.remove(&connection_id) {
            for token in entries.values() {
                token.store(true, Ordering::SeqCst);
            }
        }
    }
}

struct Shared {
    metrics: Arc<SidecarMetrics>,
    cancel_registry: Arc<CancelRegistry>,
    connections: Arc<Mutex<HashMap<u64, ServerStream>>>,
    next_connection_id: AtomicU64,
    job_tx: SyncSender<Job>,
    options: ServerOptions,
}

fn update_metric_connection_cleanup(
    metrics: &SidecarMetrics,
    connections: &Mutex<HashMap<u64, ServerStream>>,
    cancel_registry: &CancelRegistry,
    connection_id: u64,
) {
    cancel_registry.cancel_connection(connection_id);
    let mut map = connections.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    map.remove(&connection_id);
    metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
}

fn send_response(writer_tx: &Sender<ResponseMsg>, frame: Value, ack: Option<Sender<()>>) {
    let _ = writer_tx.send(ResponseMsg { frame, ack });
}

struct PendingJob {
    request: RpcRequest,
    cancel: CancelToken,
    timeout_ms: Option<u64>,
    key: String,
}

fn abandon_pending(shared: &Shared, pending: &mut Vec<PendingJob>) {
    for item in pending.drain(..) {
        shared
            .cancel_registry
            .unregister(item.request.connection_id, &item.key);
        item.cancel.store(true, Ordering::SeqCst);
        shared.metrics.cancelled_requests.fetch_add(1, Ordering::Relaxed);
    }
}

fn dispatch_pending(
    shared: &Shared,
    pending: &mut Vec<PendingJob>,
    writer_tx: &Sender<ResponseMsg>,
) {
    for item in pending.drain(..) {
        let timeout_ms = item
            .timeout_ms
            .unwrap_or(shared.options.default_timeout_ms)
            .min(3_600_000);
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let connection_id = item.request.connection_id;
        let key = item.key.clone();
        let job = Job {
            request: item.request,
            writer_tx: writer_tx.clone(),
            cancel: item.cancel,
            deadline,
        };
        match shared.job_tx.try_send(job) {
            Ok(()) => {
                shared.metrics.queued_requests.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Full(job)) => {
                shared.cancel_registry.unregister(connection_id, &key);
                shared
                    .metrics
                    .rejected_queue_full
                    .fetch_add(1, Ordering::Relaxed);
                send_response(
                    writer_tx,
                    error_response(job.request.id.clone(), &RpcError::queue_full()),
                    None,
                );
            }
            Err(TrySendError::Disconnected(_)) => {
                shared.cancel_registry.unregister(connection_id, &key);
            }
        }
    }
}

fn handle_connection(
    stream: ServerStream,
    auth: Option<Arc<TcpAuthGate>>,
    shared: Arc<Shared>,
) {
    let connection_id = shared.next_connection_id.fetch_add(1, Ordering::Relaxed);
    let registered = stream.try_clone();
    let Ok(registered) = registered else {
        shared.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
        return;
    };
    shared
        .connections
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(connection_id, registered);
    let cleanup = |shared: &Shared| {
        update_metric_connection_cleanup(
            &shared.metrics,
            &shared.connections,
            &shared.cancel_registry,
            connection_id,
        );
    };
    let mut reader = BufReader::new(stream);
    if let Some(gate) = &auth
        && perform_server_handshake(gate, &mut reader).is_err()
    {
        shared.metrics.rejected_auth.fetch_add(1, Ordering::Relaxed);
        cleanup(&shared);
        return;
    }
    let Ok(writer_stream) = reader.get_ref().try_clone() else {
        cleanup(&shared);
        return;
    };
    let _ = writer_stream.set_write_timeout(Some(Duration::from_secs(5)));
    let (writer_tx, writer_rx): (Sender<ResponseMsg>, Receiver<ResponseMsg>) = mpsc::channel();
    let writer_handle = thread::spawn(move || writer_loop(writer_stream, writer_rx));

    let max_request_bytes = shared.options.max_request_bytes;
    let mut raw_buffer: Vec<u8> = Vec::new();
    let mut pending: Vec<PendingJob> = Vec::new();
    'connection: loop {
        // 1. 解析当前缓冲区内所有完整帧；请求先进入本地 pending，不立即入队，
        //    以便同批中的取消通知/紧随其后的 EOF 在提交前生效。
        loop {
            let Some(newline) = raw_buffer.iter().position(|byte| *byte == b'\n') else {
                if raw_buffer.len() > max_request_bytes {
                    let _ = writeln!(
                        std::io::stderr(),
                        "sidecar: rejected oversized request frame"
                    );
                    send_response(
                        &writer_tx,
                        error_response(Value::Null, &RpcError::request_too_large()),
                        None,
                    );
                    break 'connection;
                }
                break;
            };
            if newline > max_request_bytes {
                let _ = writeln!(
                    std::io::stderr(),
                    "sidecar: rejected oversized request frame"
                );
                send_response(
                    &writer_tx,
                    error_response(Value::Null, &RpcError::request_too_large()),
                    None,
                );
                break 'connection;
            }
            let mut line: Vec<u8> = raw_buffer.drain(..=newline).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let value: Value = match std::str::from_utf8(&line) {
                Ok(text) => match serde_json::from_str(text) {
                    Ok(value) => value,
                    Err(_) => {
                        let _ = writeln!(std::io::stderr(), "sidecar: malformed JSON frame");
                        send_response(
                            &writer_tx,
                            error_response(Value::Null, &RpcError::parse_error()),
                            None,
                        );
                        break 'connection;
                    }
                },
                Err(_) => {
                    let _ = writeln!(std::io::stderr(), "sidecar: non-UTF-8 frame");
                    send_response(
                        &writer_tx,
                        error_response(Value::Null, &RpcError::parse_error()),
                        None,
                    );
                    break 'connection;
                }
            };
            match parse_message(value) {
                ParsedMessage::Invalid {
                    id,
                    error,
                    fatal,
                    is_notification,
                } => {
                    if is_notification {
                        let _ = writeln!(
                            std::io::stderr(),
                            "sidecar: ignored malformed notification"
                        );
                        if fatal {
                            break 'connection;
                        }
                        continue;
                    }
                    send_response(
                        &writer_tx,
                        error_response(id.unwrap_or(Value::Null), &error),
                        None,
                    );
                    if fatal || is_fatal_request_error(&error) {
                        break 'connection;
                    }
                }
                ParsedMessage::Notification { method, params, .. } => {
                    if method == "$/cancelRequest" || method == "notifications/cancelled" {
                        if let Some(id) = params
                            .as_ref()
                            .and_then(Value::as_object)
                            .and_then(|object| object.get("id").or_else(|| object.get("requestId")))
                        {
                            let _ = shared
                                .cancel_registry
                                .cancel(connection_id, &cancel_key(id));
                        }
                    }
                }
                ParsedMessage::Request(request) => {
                    let cancel: CancelToken = Arc::new(AtomicBool::new(false));
                    let key = cancel_key(&request.id);
                    shared
                        .cancel_registry
                        .register(connection_id, key.clone(), cancel.clone());
                    let timeout_ms = request.timeout_ms;
                    pending.push(PendingJob {
                        request: RpcRequest {
                            id: request.id.clone(),
                            method: request.method,
                            params: request.params,
                            protocol_version: request.protocol_version,
                            timeout_ms: request.timeout_ms,
                            connection_id,
                        },
                        cancel,
                        timeout_ms,
                        key,
                    });
                }
            }
        }

        // 2. 只要存在已完成但尚未分发的请求，就必须使用 1ms 有界短超时轮询：
        //    - 缓冲区为空：用于确认是否紧跟 EOF（断连丢弃 pending，不提交）；
        //    - 缓冲区已有下一帧半包：超时后照常分发已完成的帧，避免被半包无限期
        //      阻塞（R-01）；半包字节保留在 raw_buffer 等补齐。
        //    空闲（pending 为空）时恢复阻塞读，不忙等。
        let waiting_for_more = !pending.is_empty();
        let _ = reader.get_ref().set_read_timeout(if waiting_for_more {
            Some(Duration::from_millis(1))
        } else {
            None
        });
        let read_result = match reader.fill_buf() {
            Ok(data) => {
                if data.is_empty() {
                    Ok(0usize)
                } else {
                    let len = data.len();
                    raw_buffer.extend_from_slice(data);
                    Ok(len)
                }
            }
            Err(error) => Err(error),
        };
        match read_result {
            Ok(0) => {
                abandon_pending(&shared, &mut pending);
                break 'connection;
            }
            Ok(len) => {
                reader.consume(len);
                continue;
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                if waiting_for_more {
                    dispatch_pending(&shared, &mut pending, &writer_tx);
                }
                continue;
            }
            Err(_) => {
                abandon_pending(&shared, &mut pending);
                break 'connection;
            }
        }
    }

    abandon_pending(&shared, &mut pending);
    // 断连/退出时立即取消该连接所有已入队但未执行的请求，且必须在
    // writer join 之前完成；已进入事务的调用由存储事务保证完整提交或回滚。
    shared.cancel_registry.cancel_connection(connection_id);
    {
        let mut map = shared
            .connections
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(&connection_id);
    }
    shared.metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
    drop(writer_tx);
    let _ = writer_handle.join();
}

fn writer_loop(mut stream: ServerStream, receiver: Receiver<ResponseMsg>) {
    while let Ok(message) = receiver.recv() {
        let _ = write_frame(&mut stream, &message.frame);
        if let Some(ack) = message.ack {
            let _ = ack.send(());
        }
    }
}

fn accept_loop(
    listener: BoundListener,
    auth: Option<Arc<TcpAuthGate>>,
    shared: Arc<Shared>,
    control: ServerControl,
    connection_handles: Arc<Mutex<Vec<JoinHandle<()>>>>,
) {
    let _ = listener.set_nonblocking(true);
    loop {
        if control.is_shutdown() {
            break;
        }
        // 回收已结束的连接线程句柄，避免长期累积。
        {
            let mut handles = connection_handles
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            handles.retain(|handle| !handle.is_finished());
        }
        match listener.accept() {
            Ok(stream) => {
                let active = shared.metrics.active_connections.load(Ordering::Relaxed);
                if active >= shared.options.max_connections {
                    let _ = stream.shutdown_both();
                    continue;
                }
                shared
                    .metrics
                    .accepted_connections
                    .fetch_add(1, Ordering::Relaxed);
                shared.metrics.active_connections.fetch_add(1, Ordering::Relaxed);
                let worker_shared = shared.clone();
                let worker_auth = auth.clone();
                let handle = thread::spawn(move || {
                    handle_connection(stream, worker_auth, worker_shared);
                });
                connection_handles
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(handle);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => {
                if control.is_shutdown() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// 运行 sidecar 服务循环（在调用线程执行核心处理器，直到关停）。
pub fn serve<H: RequestHandler>(
    listener: BoundListener,
    auth: Option<Arc<TcpAuthGate>>,
    mut handler: H,
    options: ServerOptions,
    control: ServerControl,
    metrics: Arc<SidecarMetrics>,
) -> Result<(), SidecarError> {
    let (job_tx, job_rx) = mpsc::sync_channel::<Job>(options.queue_capacity.max(1));
    let connections: Arc<Mutex<HashMap<u64, ServerStream>>> = Arc::new(Mutex::new(HashMap::new()));
    let cancel_registry = Arc::new(CancelRegistry::default());
    let _ = &cancel_registry;
    let shared = Arc::new(Shared {
        metrics: metrics.clone(),
        cancel_registry,
        connections: connections.clone(),
        next_connection_id: AtomicU64::new(1),
        job_tx,
        options,
    });
    let connection_handles: Arc<Mutex<Vec<JoinHandle<()>>>> = Arc::new(Mutex::new(Vec::new()));
    let accept_handle = {
        let shared = shared.clone();
        let control = control.clone();
        let handles = connection_handles.clone();
        thread::spawn(move || accept_loop(listener, auth, shared, control, handles))
    };

    let mut last_activity = Instant::now();
    loop {
        if control.is_shutdown() {
            break;
        }
        match job_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(job) => {
                last_activity = Instant::now();
                shared.metrics.queued_requests.fetch_sub(1, Ordering::Relaxed);
                let key = cancel_key(&job.request.id);
                let connection_id = job.request.connection_id;
                if job.cancel.load(Ordering::SeqCst) {
                    shared
                        .metrics
                        .cancelled_requests
                        .fetch_add(1, Ordering::Relaxed);
                    shared
                        .cancel_registry
                        .unregister(connection_id, &key);
                    send_response(
                        &job.writer_tx,
                        error_response(
                            job.request.id.clone(),
                            &RpcError::refusal(dao_ipc_protocol::RefusalCode::CallCancelled),
                        ),
                        None,
                    );
                    continue;
                }
                if Instant::now() >= job.deadline {
                    shared
                        .metrics
                        .rejected_timeout
                        .fetch_add(1, Ordering::Relaxed);
                    shared
                        .cancel_registry
                        .unregister(connection_id, &key);
                    send_response(
                        &job.writer_tx,
                        error_response(job.request.id.clone(), &RpcError::timeout()),
                        None,
                    );
                    continue;
                }
                let outcome = handler.handle(job.request.clone(), &job.cancel);
                shared
                    .cancel_registry
                    .unregister(connection_id, &key);
                let (result, shutdown) = match outcome {
                    HandlerOutcome::Response(result) => (result, false),
                    HandlerOutcome::Shutdown(result) => (result, true),
                };
                let id = job.request.id.clone();
                let response = match result {
                    Ok(value) => result_response(id.clone(), value),
                    Err(error) => error_response(id.clone(), &error),
                };
                let encoded_len = encode_frame(&response).map(|bytes| bytes.len()).unwrap_or(usize::MAX);
                let response = if encoded_len > shared.options.max_response_bytes {
                    error_response(id, &RpcError::response_too_large())
                } else {
                    response
                };
                if shutdown {
                    let (ack_tx, ack_rx) = mpsc::channel();
                    send_response(&job.writer_tx, response, Some(ack_tx));
                    let _ = ack_rx.recv_timeout(Duration::from_millis(shared.options.graceful_timeout_ms));
                    shared.metrics.completed_requests.fetch_add(1, Ordering::Relaxed);
                    control.request_shutdown();
                    break;
                } else {
                    send_response(&job.writer_tx, response, None);
                    shared.metrics.completed_requests.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(idle_ms) = shared.options.idle_timeout_ms
                    && shared.metrics.active_connections.load(Ordering::Relaxed) == 0
                    && last_activity.elapsed() >= Duration::from_millis(idle_ms)
                {
                    control.request_shutdown();
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    // 关停：取消队列中尚未执行的请求（不提交），再中断连接。
    control.request_shutdown();
    for job in job_rx.try_iter() {
        shared.metrics.queued_requests.fetch_sub(1, Ordering::Relaxed);
        let key = cancel_key(&job.request.id);
        shared
            .cancel_registry
            .unregister(job.request.connection_id, &key);
        shared
            .metrics
            .cancelled_requests
            .fetch_add(1, Ordering::Relaxed);
        send_response(
            &job.writer_tx,
            error_response(
                job.request.id.clone(),
                &RpcError::refusal(dao_ipc_protocol::RefusalCode::CallCancelled),
            ),
            None,
        );
    }
    let _ = accept_handle.join();
    {
        let map = connections
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for stream in map.values() {
            let _ = stream.shutdown_both();
        }
    }
    let handles: Vec<JoinHandle<()>> = {
        let mut guards = connection_handles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guards.drain(..).collect()
    };
    for handle in handles {
        let _ = handle.join();
    }
    Ok(())
}

/// 写入协议帧（供客户端/测试复用）。
pub fn write_json_frame<W: Write>(writer: &mut W, frame: &Value) -> std::io::Result<()> {
    write_frame(writer, frame)
}

/// 读取协议帧（供客户端/测试复用）。
pub fn read_json_frame<R: BufRead>(reader: &mut R, max_bytes: usize) -> std::io::Result<Option<Value>> {
    match read_frame(reader, max_bytes)? {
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
