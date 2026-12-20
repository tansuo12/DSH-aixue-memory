// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 版本化 UI DTO/RPC 字段与兼容协商（T-C02 C2 / §3.3.2）。
//!
//! 在保持 30 个方法名、位置参数顺序与双层信封不变的前提下，为 UI RPC 请求 DTO
//! 增加 `protocolVersion` / `apiVersion` 字段，并提供兼容协商：
//! - 请求级 `protocolVersion` / `apiVersion` 缺失时按当前版本兼容（旧客户端不传版本仍可用）；
//! - 显式传入不支持的版本时以 `MEMORY_INPUT_INVALID` 拒绝（不新增稳定码）；
//! - 握手 `initialize_ui_rpc` 要求显式 `protocolVersion`，与 sidecar `initialize` 口径一致。
//! 版本值 `1.0` 与 sidecar 协议版本对齐；不修改既有 `SIDECAR_METHODS`（22 方法）。

use serde_json::{Map, Value};

use crate::constants::UI_METHODS;
use crate::error::{UiError, UiResult};

/// UI 协议名。
pub const UI_PROTOCOL_NAME: &str = "dsh-dao-ui";
/// UI 协议当前版本（与 sidecar `1.0` 对齐）。
pub const UI_PROTOCOL_VERSION: &str = "1.0";
/// UI RPC 传输无关 DTO 当前 API 版本。
pub const UI_RPC_API_VERSION: &str = "1.0";
/// UI 协议受支持版本集合（仅当前版本，不降级猜测）。
pub const UI_SUPPORTED_PROTOCOL_VERSIONS: [&str; 1] = [UI_PROTOCOL_VERSION];

/// 协商 UI 协议版本：
/// - `None`：请求级兼容缺省，返回当前版本；
/// - `Some("1.0")`：匹配；
/// - 其他：`MEMORY_INPUT_INVALID` 拒绝。
pub fn negotiate_protocol_version(requested: Option<&str>) -> UiResult<&'static str> {
    match requested {
        None => Ok(UI_PROTOCOL_VERSION),
        Some(version) => UI_SUPPORTED_PROTOCOL_VERSIONS
            .iter()
            .copied()
            .find(|supported| *supported == version)
            .ok_or_else(|| {
                UiError::input_invalid(format!(
                    "unsupported protocolVersion: {version}; supported: {UI_PROTOCOL_VERSION}"
                ))
            }),
    }
}

/// 协商 UI RPC `apiVersion`（缺省兼容当前版本，不匹配拒绝）。
pub fn negotiate_api_version(requested: Option<&str>) -> UiResult<&'static str> {
    match requested {
        None => Ok(UI_RPC_API_VERSION),
        Some(version) if version == UI_RPC_API_VERSION => Ok(UI_RPC_API_VERSION),
        Some(version) => Err(UiError::input_invalid(format!(
            "unsupported apiVersion: {version}; supported: {UI_RPC_API_VERSION}"
        ))),
    }
}

/// 版本化 UI RPC 请求 DTO（传输无关；方法签名/参数顺序保持不变）。
#[derive(Debug, Clone, PartialEq)]
pub struct UiRpcRequest {
    pub method: String,
    pub params: Vec<Value>,
    pub protocol_version: Option<String>,
    pub api_version: Option<String>,
}

impl UiRpcRequest {
    /// 构造显式携带当前版本的请求。
    pub fn new(method: impl Into<String>, params: Vec<Value>) -> Self {
        Self {
            method: method.into(),
            params,
            protocol_version: Some(UI_PROTOCOL_VERSION.to_owned()),
            api_version: Some(UI_RPC_API_VERSION.to_owned()),
        }
    }

    /// 解析版本化请求对象：`method`、`params`（位置参数数组）、可选 `protocolVersion`/`apiVersion`。
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let Some(object) = value.as_object() else {
            return Err(UiError::input_invalid("request must be a JSON object"));
        };
        for key in object.keys() {
            if !matches!(
                key.as_str(),
                "method" | "params" | "protocolVersion" | "apiVersion"
            ) {
                return Err(UiError::input_invalid(format!(
                    "request.{key} is not a versioned UI RPC field"
                )));
            }
        }
        let method = object
            .get("method")
            .and_then(Value::as_str)
            .filter(|method| !method.is_empty())
            .ok_or_else(|| UiError::input_invalid("request.method must be a non-empty string"))?
            .to_owned();
        let params = match object.get("params") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items.clone(),
            Some(_) => {
                return Err(UiError::input_invalid(
                    "request.params must be a positional array",
                ));
            }
        };
        let protocol_version = match object.get("protocolVersion") {
            None | Some(Value::Null) => None,
            Some(Value::String(version)) => Some(version.clone()),
            Some(_) => {
                return Err(UiError::input_invalid(
                    "request.protocolVersion must be a string",
                ));
            }
        };
        let api_version = match object.get("apiVersion") {
            None | Some(Value::Null) => None,
            Some(Value::String(version)) => Some(version.clone()),
            Some(_) => {
                return Err(UiError::input_invalid(
                    "request.apiVersion must be a string",
                ));
            }
        };
        Ok(Self {
            method,
            params,
            protocol_version,
            api_version,
        })
    }

    /// 协商本请求携带的协议版本与 API 版本（缺失按当前版本兼容）。
    pub fn negotiate(&self) -> UiResult<&'static str> {
        let protocol = negotiate_protocol_version(self.protocol_version.as_deref())?;
        negotiate_api_version(self.api_version.as_deref())?;
        Ok(protocol)
    }

    /// 序列化为版本化请求 JSON（可选版本字段缺省时省略）。
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("method".to_owned(), Value::String(self.method.clone()));
        map.insert("params".to_owned(), Value::Array(self.params.clone()));
        if let Some(version) = &self.protocol_version {
            map.insert("protocolVersion".to_owned(), Value::String(version.clone()));
        }
        if let Some(version) = &self.api_version {
            map.insert("apiVersion".to_owned(), Value::String(version.clone()));
        }
        Value::Object(map)
    }
}

/// UI RPC 握手结果 DTO。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiInitializeResult {
    pub protocol: &'static str,
    pub protocol_version: &'static str,
    pub api_version: &'static str,
    pub supported_protocol_versions: Vec<&'static str>,
    pub methods: Vec<&'static str>,
}

impl UiInitializeResult {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("protocol".to_owned(), Value::String(self.protocol.to_owned()));
        map.insert(
            "protocolVersion".to_owned(),
            Value::String(self.protocol_version.to_owned()),
        );
        map.insert(
            "apiVersion".to_owned(),
            Value::String(self.api_version.to_owned()),
        );
        map.insert(
            "supportedProtocolVersions".to_owned(),
            Value::Array(
                self.supported_protocol_versions
                    .iter()
                    .map(|version| Value::String((*version).to_owned()))
                    .collect(),
            ),
        );
        map.insert(
            "methods".to_owned(),
            Value::Array(
                self.methods
                    .iter()
                    .map(|method| Value::String((*method).to_owned()))
                    .collect(),
            ),
        );
        Value::Object(map)
    }
}

/// UI RPC 握手：`protocolVersion` 必须显式提供且受支持（与 sidecar `initialize` 一致）。
pub fn initialize_ui_rpc(requested: Option<&str>) -> UiResult<UiInitializeResult> {
    let Some(version) = requested else {
        return Err(UiError::input_invalid(
            "initialize requires protocolVersion",
        ));
    };
    let negotiated = negotiate_protocol_version(Some(version))?;
    Ok(UiInitializeResult {
        protocol: UI_PROTOCOL_NAME,
        protocol_version: negotiated,
        api_version: UI_RPC_API_VERSION,
        supported_protocol_versions: UI_SUPPORTED_PROTOCOL_VERSIONS.to_vec(),
        methods: UI_METHODS.iter().map(|spec| spec.name).collect(),
    })
}
