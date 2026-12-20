// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 位置参数分发（保持 T-C02 方法名、参数顺序与显式尾参）与双层信封出口。

use serde_json::Value;

use crate::constants::{UI_METHODS, ui_method_spec};
use crate::config::MAX_SAFE_INTEGER;
use crate::envelope::RemoteResult;
use crate::error::{UiError, UiLocalErrorCode};
use crate::host::UiHost;
use crate::version::UiRpcRequest;
use crate::wire::{
    AliasBackfillResult, AliasList, AliasRetireResult, BatchResult, CandidateList, ConfirmResult,
    ForgettingConfirmResult, ForgettingDismissResult, ForgettingProposalList, MemoryDraft,
    MemoryList, MemoryMutationResult, P2DreamDraft, P2DreamList, P2DreamResult, P2FeedbackDraft,
    P2FeedbackResult, P2MaintenanceResult, P2StatusResult, ReviewAlertResult, RuntimeInfoResult,
    TagList, TagMutationResult, VectorIndexRebuildResult, WakeTelemetryResult,
    local_refusal_json, refusal_json,
};

fn string_param(value: &Value, name: &str) -> Result<String, UiError> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| UiError::input_invalid(format!("{name} must be a string")))
}

fn optional_string_param(value: &Value, name: &str) -> Result<Option<String>, UiError> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        _ => Err(UiError::input_invalid(format!(
            "{name} must be a string or null"
        ))),
    }
}

/// JavaScript `Number.isSafeInteger` 语义：非数字/非整数/越界返回 `None`。
fn safe_int_param(value: &Value) -> Option<i64> {
    let Value::Number(number) = value else {
        return None;
    };
    let integer = if let Some(value) = number.as_i64() {
        value
    } else if let Some(value) = number.as_u64() {
        i64::try_from(value).ok()?
    } else {
        let float = number.as_f64()?;
        if !float.is_finite() || float.fract() != 0.0 {
            return None;
        }
        if float < -(MAX_SAFE_INTEGER as f64) || float > MAX_SAFE_INTEGER as f64 {
            return None;
        }
        float as i64
    };
    if !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&integer) {
        return None;
    }
    Some(integer)
}

impl UiHost {
    /// 负载层入口：返回方法负载 JSON（`{ok:true,...}` 或 `PanelRefusal {ok:false,code}`）。
    ///
    /// 位置参数个数必须等于方法元数据声明的 `arity`（可选尾参也须显式占位）。
    pub fn invoke(&mut self, method: &str, params: &[Value]) -> Value {
        let Some(spec) = ui_method_spec(method) else {
            return local_refusal_json(UiLocalErrorCode::PanelUnavailable);
        };
        if params.len() != spec.arity {
            return refusal_json(&UiError::input_invalid(format!(
                "{method} expects {} positional argument(s), got {}",
                spec.arity,
                params.len()
            )));
        }
        match self.dispatch(method, params) {
            Ok(value) => value,
            Err(error) => refusal_json(&error),
        }
    }

    /// 负载层入口（JSON 参数数组）：非数组参数按 `MEMORY_INPUT_INVALID` 拒绝。
    pub fn invoke_params(&mut self, method: &str, params: &Value) -> Value {
        match params {
            Value::Null => self.invoke(method, &[]),
            Value::Array(items) => self.invoke(method, items),
            _ => refusal_json(&UiError::input_invalid(
                "positional params must be a JSON array",
            )),
        }
    }

    /// 外层信封入口（T-B03 O-B03-01）：
    /// - 已投递负载：`{ok:true,value:<payload>}`（负载内仍可能是 `PanelRefusal`）；
    /// - 未知方法/参数个数错误：`{ok:false,error:{code}}`。
    pub fn invoke_remote(&mut self, method: &str, params: &[Value]) -> Value {
        let Some(spec) = ui_method_spec(method) else {
            return RemoteResult::failure(UiLocalErrorCode::PanelUnavailable.as_str()).to_json();
        };
        if params.len() != spec.arity {
            return RemoteResult::failure("MEMORY_INPUT_INVALID").to_json();
        }
        let payload = self.invoke(method, params);
        RemoteResult::ok(payload).to_json()
    }

    /// 版本化 RPC 入口：先协商 `protocolVersion` / `apiVersion`，再调用既有 30 方法分发；
    /// 返回负载层形状（`{ok:true,...}` / `PanelRefusal`），双层信封与 30 方法签名不变。
    pub fn invoke_rpc(&mut self, request: &UiRpcRequest) -> Value {
        match request.negotiate() {
            Ok(_) => self.invoke(&request.method, &request.params),
            Err(error) => refusal_json(&error),
        }
    }

    /// 版本化 RPC JSON 入口：解析请求 DTO（含可选 `protocolVersion` / `apiVersion`）后分发。
    pub fn invoke_rpc_json(&mut self, value: &Value) -> Value {
        match UiRpcRequest::from_json(value) {
            Ok(request) => self.invoke_rpc(&request),
            Err(error) => refusal_json(&error),
        }
    }

    fn dispatch(&mut self, method: &str, params: &[Value]) -> Result<Value, UiError> {
        match method {
            "list" => Ok(CandidateList::Ok(self.list()?).to_json()),
            "memories" => {
                let query = optional_string_param(&params[0], "query")?;
                let tag = optional_string_param(&params[1], "tag")?;
                let limit = safe_int_param(&params[2]);
                let offset = safe_int_param(&params[3]);
                let page = self.memories(query.as_deref(), tag.as_deref(), limit, offset)?;
                Ok(MemoryList::Ok(page).to_json())
            }
            "tags" => Ok(TagList::Ok(self.tags()?).to_json()),
            "runtimeInfo" => {
                let (started_at, embedding) = self.runtime_info()?;
                Ok(RuntimeInfoResult::Ok {
                    started_at,
                    embedding,
                }
                .to_json())
            }
            "rebuildVectorIndex" => {
                let (cleared, cleared_alias_vectors) = self.rebuild_vector_index()?;
                Ok(VectorIndexRebuildResult::Ok {
                    cleared,
                    cleared_alias_vectors,
                }
                .to_json())
            }
            "testEmbedding" => Ok(self.test_embedding(Some(&params[0])).to_json()),
            "confirm" => {
                let id = string_param(&params[0], "memoryId")?;
                self.confirm(&id)?;
                Ok(ConfirmResult::Ok.to_json())
            }
            "reject" => {
                let id = string_param(&params[0], "memoryId")?;
                self.reject(&id)?;
                Ok(ConfirmResult::Ok.to_json())
            }
            "confirmMany" => {
                let ids = Self::read_ids(&params[0])?;
                Ok(BatchResult::Ok(self.confirm_many(&ids)?).to_json())
            }
            "rejectMany" => {
                let ids = Self::read_ids(&params[0])?;
                Ok(BatchResult::Ok(self.reject_many(&ids)?).to_json())
            }
            "aliases" => {
                let subject = string_param(&params[0], "subjectId")?;
                let facet = string_param(&params[1], "facetId")?;
                Ok(AliasList::Ok(self.aliases(&subject, &facet)?).to_json())
            }
            "retireAlias" => {
                let subject = string_param(&params[0], "subjectId")?;
                let facet = string_param(&params[1], "facetId")?;
                let text = string_param(&params[2], "text")?;
                let count = self.retire_alias(&subject, &facet, &text)?;
                Ok(AliasRetireResult::Ok(count).to_json())
            }
            "backfillAliases" => {
                let langs = match params[0].as_array() {
                    Some(items) => {
                        let mut out = Vec::with_capacity(items.len());
                        for (index, item) in items.iter().enumerate() {
                            out.push(string_param(item, &format!("langs[{index}]"))?);
                        }
                        out
                    }
                    None => {
                        return Err(UiError::input_invalid("langs must be an array"));
                    }
                };
                let limit = safe_int_param(&params[1]);
                let outcome = self.backfill_aliases(&langs, limit)?;
                Ok(AliasBackfillResult::Ok {
                    examined: outcome.examined,
                    proposed: outcome.proposed,
                    skipped: outcome.skipped,
                    failed: outcome.failed,
                }
                .to_json())
            }
            "wakeTelemetry" => Ok(WakeTelemetryResult::Ok(self.wake_telemetry()?).to_json()),
            "reviewAlert" => Ok(ReviewAlertResult::Ok(self.review_alert()?).to_json()),
            "forgettingProposals" => {
                Ok(ForgettingProposalList::Ok(self.forgetting_proposals()?).to_json())
            }
            "confirmForgetting" => {
                let proposal_id = string_param(&params[0], "proposalId")?;
                let consent = params[1].as_bool() == Some(true);
                let value = self.confirm_forgetting(&proposal_id, consent)?;
                Ok(ForgettingConfirmResult::Ok(value).to_json())
            }
            "dismissForgetting" => {
                let proposal_id = string_param(&params[0], "proposalId")?;
                self.dismiss_forgetting(&proposal_id)?;
                Ok(ForgettingDismissResult::Ok.to_json())
            }
            "p2Status" => Ok(P2StatusResult::Ok(self.p2_status()?).to_json()),
            "p2DreamProposals" => Ok(P2DreamList::Ok(self.p2_dream_proposals()?).to_json()),
            "proposeP2Dream" => {
                let draft = P2DreamDraft::from_json(&params[0])?;
                Ok(P2DreamResult::Ok(self.propose_p2_dream(&draft)?).to_json())
            }
            "decideP2Dream" => {
                let proposal_id = string_param(&params[0], "proposalId")?;
                let decision = string_param(&params[1], "decision")?;
                Ok(P2DreamResult::Ok(self.decide_p2_dream(&proposal_id, &decision)?).to_json())
            }
            "recordP2Feedback" => {
                let draft = P2FeedbackDraft::from_json(&params[0])?;
                Ok(P2FeedbackResult::Ok(self.record_p2_feedback(&draft)?).to_json())
            }
            "runP2Maintenance" => {
                Ok(P2MaintenanceResult::Ok(self.run_p2_maintenance()?).to_json())
            }
            "create" => {
                let draft = MemoryDraft::from_json(&params[0])?;
                Ok(MemoryMutationResult::Ok(self.create(&draft)?).to_json())
            }
            "update" => {
                let memory_id = string_param(&params[0], "memoryId")?;
                let draft = MemoryDraft::from_json(&params[1])?;
                Ok(MemoryMutationResult::Ok(self.update(&memory_id, &draft)?).to_json())
            }
            "deleteMemory" => {
                let memory_id = string_param(&params[0], "memoryId")?;
                self.delete_memory(&memory_id)?;
                Ok(ConfirmResult::Ok.to_json())
            }
            "deleteMany" => {
                let ids = Self::read_ids(&params[0])?;
                Ok(BatchResult::Ok(self.delete_many(&ids)?).to_json())
            }
            "renameTag" => {
                let from = string_param(&params[0], "from")?;
                let to = string_param(&params[1], "to")?;
                Ok(TagMutationResult::Ok(self.rename_tag(&from, &to)?).to_json())
            }
            "deleteTag" => {
                let tag = string_param(&params[0], "tag")?;
                Ok(TagMutationResult::Ok(self.delete_tag(&tag)?).to_json())
            }
            _ => Err(UiError::panel_unavailable(format!(
                "unknown UI method: {method}"
            ))),
        }
    }

    /// 方法元数据全集（供契约核对）。
    pub fn method_specs() -> &'static [crate::constants::UiMethodSpec] {
        &UI_METHODS
    }
}
