// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Remote 桥接：把宿主 Remote 调用转发到 sidecar JSON-RPC 协议（`1.0`）。
//!
//! - 协议名/版本/方法清单全部引用 `dao-ipc-protocol` 单一来源；
//! - 只转发 `SIDECAR_METHODS`（22 个）中的 18 个业务方法（排除 `initialize`、
//!   `shutdown`、`$/cancelRequest`、`notifications/initialized`），不实现 T-I20 的 30 个 UI 方法；
//! - 保留两层信封：外层 `RemoteResult<T>`（`{ok:true,value}` / `{ok:false,error:{code}}`）
//!   与 DAO 负载层 `PanelRefusal`（`{ok:false,code}`）；
//! - 不新增稳定错误码：领域码取 `error.data.code`，其余复用既有 `MEMORY_*` 码。

use std::path::Path;

use dao_ipc_protocol::{PROTOCOL_NAME, PROTOCOL_VERSION, SIDECAR_METHODS};
use serde_json::{Value, json};

use crate::client::SidecarClient;
use crate::error::SidecarError;

use super::AdapterError;

/// 既有稳定码（契约 §6.1 / T-C02 §10 词汇，非新增码）。
pub const CODE_PANEL_UNAVAILABLE: &str = "MEMORY_PANEL_UNAVAILABLE";
pub const CODE_INPUT_INVALID: &str = "MEMORY_INPUT_INVALID";

/// `initialize` 成功后的服务端身份。
#[derive(Debug, Clone, PartialEq)]
pub struct InitializeInfo {
    pub protocol: String,
    pub protocol_version: String,
    pub server_version: String,
    pub methods: Vec<String>,
    pub adr_entries: Vec<String>,
    pub raw: Value,
}

/// Remote 失败负载（`code` 为稳定码，`rpc_code` 为 JSON-RPC 错误码）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFailure {
    pub code: String,
    pub rpc_code: Option<i64>,
    pub message: String,
}

/// 单次 Remote 调用结果。
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteResponse {
    Ok(Value),
    Err(RemoteFailure),
}

impl RemoteResponse {
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok(_))
    }

    pub fn value(&self) -> Option<&Value> {
        match self {
            Self::Ok(value) => Some(value),
            Self::Err(_) => None,
        }
    }

    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Ok(_) => None,
            Self::Err(failure) => Some(failure.code.as_str()),
        }
    }

    /// 外层 `RemoteResult<T>` 信封（T-B03 O-B03-01）。
    pub fn to_remote_result_json(&self) -> Value {
        match self {
            Self::Ok(value) => json!({ "ok": true, "value": value }),
            Self::Err(failure) => json!({
                "ok": false,
                "error": { "code": failure.code },
            }),
        }
    }

    /// DAO 负载层 `PanelRefusal` 信封（T-C02 §2 C2 / §10）。
    pub fn to_panel_json(&self) -> Value {
        match self {
            Self::Ok(value) => json!({ "ok": true, "value": value }),
            Self::Err(failure) => json!({ "ok": false, "code": failure.code }),
        }
    }

    fn failure(code: &str, rpc_code: Option<i64>, message: &str) -> Self {
        Self::Err(RemoteFailure {
            code: code.to_owned(),
            rpc_code,
            message: message.to_owned(),
        })
    }
}

/// 基于 `SidecarClient` 的版本化 Remote 桥。
pub struct RemoteBridge {
    client: SidecarClient,
    initialized: bool,
    initialize_info: Option<InitializeInfo>,
}

impl RemoteBridge {
    pub fn from_client(client: SidecarClient) -> Self {
        Self {
            client,
            initialized: false,
            initialize_info: None,
        }
    }

    /// 连接 Unix 文件系统 socket。
    #[cfg(unix)]
    pub fn connect_unix(path: &Path) -> Result<Self, AdapterError> {
        SidecarClient::connect_unix(path)
            .map(Self::from_client)
            .map_err(|error| AdapterError::Io { kind: error.kind() })
    }

    /// 连接 127.0.0.1 TCP 并完成一次性令牌握手。
    pub fn connect_tcp_with_token_file(token_file: &Path) -> Result<Self, AdapterError> {
        SidecarClient::connect_tcp_with_token_file(token_file)
            .map(Self::from_client)
            .map_err(|error| match error {
                SidecarError::Io(io) => AdapterError::Io { kind: io.kind() },
                other => AdapterError::Sidecar(other),
            })
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn initialize_info(&self) -> Option<&InitializeInfo> {
        self.initialize_info.as_ref()
    }

    /// 发送 `initialize` 并严格校验协议名与版本（`1.0`，不做降级协商）。
    pub fn initialize(&mut self) -> Result<InitializeInfo, AdapterError> {
        let response = self
            .client
            .initialize()
            .map_err(|error| AdapterError::Io { kind: error.kind() })?;
        if let Some(error) = response.get("error") {
            let rpc_code = error.get("code").and_then(Value::as_i64);
            let supported = error
                .pointer("/data/supportedProtocolVersions")
                .cloned()
                .unwrap_or(Value::Null);
            return Err(AdapterError::ProtocolRejected {
                rpc_code,
                supported: supported
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
        let result = response
            .get("result")
            .cloned()
            .ok_or(AdapterError::ProtocolRejected {
                rpc_code: None,
                supported: Vec::new(),
            })?;
        let protocol = result
            .get("protocol")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let protocol_version = result
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if protocol != PROTOCOL_NAME || protocol_version != PROTOCOL_VERSION {
            return Err(AdapterError::ProtocolMismatch {
                expected: PROTOCOL_VERSION,
                actual: protocol_version,
            });
        }
        let server_version = result
            .get("serverVersion")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let methods = string_list(result.get("methods"));
        let adr_entries = string_list(result.get("adrEntries"));
        let info = InitializeInfo {
            protocol,
            protocol_version,
            server_version,
            methods,
            adr_entries,
            raw: result,
        };
        self.initialized = true;
        self.initialize_info = Some(info.clone());
        Ok(info)
    }

    /// 判断方法是否允许经本桥转发（排除 `initialize`/`shutdown`/通知与取消）。
    pub fn is_bridge_method(method: &str) -> bool {
        SIDECAR_METHODS.contains(&method)
            && !matches!(
                method,
                "initialize" | "shutdown" | "$/cancelRequest" | "notifications/initialized"
            )
    }

    /// 调用一个已允许的 sidecar 方法；传输失败与协议错误统一转为稳定拒绝码。
    pub fn call(&mut self, method: &str, params: Option<Value>) -> RemoteResponse {
        if !self.initialized {
            return RemoteResponse::failure(CODE_PANEL_UNAVAILABLE, None, "bridge is not initialized");
        }
        if !Self::is_bridge_method(method) {
            return RemoteResponse::failure(
                CODE_INPUT_INVALID,
                None,
                "method is not exposed by the sidecar bridge",
            );
        }
        let response = match self.client.request(method, params) {
            Ok(response) => response,
            Err(_) => {
                return RemoteResponse::failure(
                    CODE_PANEL_UNAVAILABLE,
                    None,
                    "sidecar transport unavailable",
                );
            }
        };
        if let Some(result) = response.get("result") {
            return RemoteResponse::Ok(result.clone());
        }
        if let Some(error) = response.get("error") {
            let rpc_code = error.get("code").and_then(Value::as_i64);
            let data_code = error
                .pointer("/data/code")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(256)
                .collect::<String>();
            let code = data_code.unwrap_or_else(|| match rpc_code {
                Some(-32602) => CODE_INPUT_INVALID.to_owned(),
                _ => CODE_PANEL_UNAVAILABLE.to_owned(),
            });
            return RemoteResponse::Err(RemoteFailure {
                code,
                rpc_code,
                message,
            });
        }
        RemoteResponse::failure(
            CODE_PANEL_UNAVAILABLE,
            None,
            "malformed sidecar response envelope",
        )
    }

    /// 请求 `shutdown`（仅在已初始化时）。
    pub fn shutdown(&mut self) -> Result<(), AdapterError> {
        if !self.initialized {
            return Ok(());
        }
        self.client
            .shutdown()
            .map(|_| ())
            .map_err(|error| AdapterError::Io { kind: error.kind() })
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelopes_keep_both_layers() {
        let ok = RemoteResponse::Ok(json!({"pong": true}));
        assert_eq!(ok.to_remote_result_json(), json!({"ok": true, "value": {"pong": true}}));
        assert_eq!(ok.to_panel_json(), json!({"ok": true, "value": {"pong": true}}));
        let failure = RemoteResponse::failure("MEMORY_DISABLED", Some(-32000), "disabled");
        assert_eq!(
            failure.to_remote_result_json(),
            json!({"ok": false, "error": {"code": "MEMORY_DISABLED"}})
        );
        assert_eq!(
            failure.to_panel_json(),
            json!({"ok": false, "code": "MEMORY_DISABLED"})
        );
    }

    #[test]
    fn bridge_method_filter_excludes_lifecycle_methods() {
        assert!(RemoteBridge::is_bridge_method("ping"));
        assert!(RemoteBridge::is_bridge_method("status/get"));
        assert!(RemoteBridge::is_bridge_method("tools/list"));
        assert!(!RemoteBridge::is_bridge_method("initialize"));
        assert!(!RemoteBridge::is_bridge_method("shutdown"));
        assert!(!RemoteBridge::is_bridge_method("$/cancelRequest"));
        assert!(!RemoteBridge::is_bridge_method("notifications/initialized"));
        assert!(!RemoteBridge::is_bridge_method("daoMemoryPanel.list"));
        let allowed = SIDECAR_METHODS
            .iter()
            .filter(|method| RemoteBridge::is_bridge_method(method))
            .count();
        assert_eq!(allowed, 18, "bridge allowlist is 22 sidecar methods minus 4 lifecycle methods");
    }
}
