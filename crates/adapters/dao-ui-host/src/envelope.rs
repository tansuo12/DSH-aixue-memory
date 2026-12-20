// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 双层信封（T-B03 O-B03-01 分层）：
//!
//! - 外层 `RemoteResult`：`{ok:true,value:<payload>}` 或 `{ok:false,error:{code}}`；
//! - 负载层：方法自身返回 `{ok:true,...}` 或 `PanelRefusal {ok:false,code}`。
//!
//! T-C02 同时存在 `{ok:false,code}`（§2/§4）与 `{ok:false,error:{code}}`（§12）
//! 两种失败写法；本模块同时提供两层形状，DEC-03 待裁定（见实现报告）。

use serde_json::{Map, Value};

use crate::wire::PanelRefusal;

/// 外层信封错误体：`{"code":"..."}`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteError {
    pub code: String,
}

impl RemoteError {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into() }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("code".to_owned(), Value::String(self.code.clone()));
        Value::Object(map)
    }
}

/// 外层 Remote 信封：`{ok,value}` / `{ok:false,error:{code}}`。
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteResult {
    /// 成功投递（`value` 可以是方法负载层的成功或拒绝形状）。
    Ok(Value),
    /// 外层失败（`{ok:false,error:{code}}`）。
    Failure(RemoteError),
}

impl RemoteResult {
    /// 构造外层成功信封。
    pub fn ok(value: Value) -> Self {
        Self::Ok(value)
    }

    /// 构造外层失败信封。
    pub fn failure(code: impl Into<String>) -> Self {
        Self::Failure(RemoteError::new(code))
    }

    /// 序列化为契约外层形状。
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        match self {
            Self::Ok(value) => {
                map.insert("ok".to_owned(), Value::Bool(true));
                map.insert("value".to_owned(), value.clone());
            }
            Self::Failure(error) => {
                map.insert("ok".to_owned(), Value::Bool(false));
                map.insert("error".to_owned(), error.to_json());
            }
        }
        Value::Object(map)
    }
}

impl From<PanelRefusal> for Value {
    fn from(refusal: PanelRefusal) -> Self {
        refusal.to_json()
    }
}
