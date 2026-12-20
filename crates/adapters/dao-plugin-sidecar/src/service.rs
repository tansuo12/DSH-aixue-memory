// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! sidecar 业务装配：把 T-I14/T-I15/T-I24 的记忆服务、工具注册表、能力守卫与
//! 管理面投影成版本化 JSON-RPC 方法；实现 ADR-001 四入口与能力 token 校验。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use dao_config::document::ResolvedConfigDocument;
use dao_core::ledger::{RecordKind, Scope};
use dao_ipc_protocol::capability::{
    CapabilityIssuer, KernelCallInput, KernelEntry, RefusalCode, authorize_kernel_call,
};
use dao_ipc_protocol::{PROTOCOL_VERSION, SERVER_VERSION, SIDECAR_METHODS};
use dao_memory::config::{CapabilityAction, MemoryCoreConfig};
use dao_memory::context::{
    ContextAssemblyRequest, ContextBudgets, ContextZones, assemble_context,
};
use dao_memory::error::MemoryError;
use dao_memory::service::MemoryService;
use dao_memory::tool_handlers::ToolStore;
use dao_memory::tools::ToolSession;
use dao_memory::tool_registry::{MemoryToolRegistry, ToolDependencies};
use dao_memory::types::{CandidateFacet, WakeEvent, WakeTrigger};
use serde_json::{Map, Value, json};

use crate::config::TransportKind;
use crate::error::SidecarError;

/// 服务端运行指标（跨连接共享）。
#[derive(Debug, Default)]
pub struct SidecarMetrics {
    pub active_connections: AtomicUsize,
    pub accepted_connections: AtomicU64,
    pub queued_requests: AtomicUsize,
    pub completed_requests: AtomicU64,
    pub rejected_queue_full: AtomicU64,
    pub rejected_auth: AtomicU64,
    pub rejected_timeout: AtomicU64,
    pub cancelled_requests: AtomicU64,
}

/// 服务端上限（镜像配置，供 status 与响应大小约束使用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceLimits {
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub queue_capacity: usize,
    pub max_connections: usize,
    pub request_timeout_ms: u64,
}

/// 记忆服务默认 scope（与 MCP 默认一致）。
pub fn default_scope() -> Scope {
    Scope {
        tenant_id: "local".to_owned(),
        workspace_id: "workspace".to_owned(),
        owner_id: "host".to_owned(),
    }
}

/// 规范化 scope 字符串：`tenant:<t>/workspace:<w>/owner:<o>`。
pub fn canonical_scope(scope: &Scope) -> String {
    format!(
        "tenant:{}/workspace:{}/owner:{}",
        scope.tenant_id, scope.workspace_id, scope.owner_id
    )
}

fn parse_scope_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() && text.len() <= 512 => Some(text.clone()),
        Value::Object(_) => Scope::from_json(value).ok().map(|scope| canonical_scope(&scope)),
        _ => None,
    }
}

fn parse_scope_param(value: Option<&Value>) -> Result<Option<String>, dao_ipc_protocol::RpcError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => parse_scope_value(value)
            .map(Some)
            .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params("scope must be a string or scope object")),
    }
}

/// sidecar 记忆/协议业务状态（单线程拥有，不要求 Send）。
pub struct SidecarService {
    memory_config: MemoryCoreConfig,
    registry: MemoryToolRegistry,
    memory_service: MemoryService,
    issuer: CapabilityIssuer,
    bound_scope: Scope,
    document: Option<ResolvedConfigDocument>,
    transport: TransportKind,
    limits: ServiceLimits,
    metrics: Arc<SidecarMetrics>,
    started_at: Instant,
    started_unix_ms: i64,
    committed_calls: u64,
    issued_capabilities: u64,
}

fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn map_memory_error(error: MemoryError) -> dao_ipc_protocol::RpcError {
    let violations: Vec<String> = error
        .violations()
        .iter()
        .map(|violation| violation.as_str().to_owned())
        .collect();
    dao_ipc_protocol::RpcError::domain(error.code_str(), &violations)
}

fn params_object(
    params: Option<&Value>,
) -> Result<Map<String, Value>, dao_ipc_protocol::RpcError> {
    match params {
        None => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(_) => Err(dao_ipc_protocol::RpcError::invalid_params(
            "params must be a JSON object",
        )),
    }
}

fn required_string(
    object: &Map<String, Value>,
    key: &str,
) -> Result<String, dao_ipc_protocol::RpcError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params(format!("missing or invalid {key}")))
}

fn optional_string(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, dao_ipc_protocol::RpcError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(dao_ipc_protocol::RpcError::invalid_params(format!(
            "{key} must be a string"
        ))),
    }
}

fn parse_action(value: &str) -> Option<CapabilityAction> {
    CapabilityAction::parse(value)
}

fn parse_scope_components(
    value: &Value,
) -> Result<Scope, dao_ipc_protocol::RpcError> {
    Scope::from_json(value).map_err(|_| {
        dao_ipc_protocol::RpcError::invalid_params(
            "scope must contain tenantId, workspaceId and ownerId",
        )
    })
}

fn parse_zones(value: Option<&Value>) -> Result<ContextZones, dao_ipc_protocol::RpcError> {
    let Some(value) = value else {
        return Ok(ContextZones::default());
    };
    let Some(object) = value.as_object() else {
        return Err(dao_ipc_protocol::RpcError::invalid_params(
            "zones must be an object",
        ));
    };
    for key in object.keys() {
        if !matches!(key.as_str(), "p0" | "p1" | "p2" | "p3" | "p4") {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "zones only accepts p0..p4",
            ));
        }
    }
    let parse_zone = |key: &str| -> Result<Option<Vec<String>>, dao_ipc_protocol::RpcError> {
        match object.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let Some(text) = item.as_str() else {
                        return Err(dao_ipc_protocol::RpcError::invalid_params(
                            "zone entries must be strings",
                        ));
                    };
                    out.push(text.to_owned());
                }
                Ok(Some(out))
            }
            Some(_) => Err(dao_ipc_protocol::RpcError::invalid_params(
                "zone entries must be arrays of strings",
            )),
        }
    };
    Ok(ContextZones {
        p0: parse_zone("p0")?,
        p1: parse_zone("p1")?,
        p2: parse_zone("p2")?,
        p3: parse_zone("p3")?,
        p4: parse_zone("p4")?,
    })
}

fn parse_budgets(value: Option<&Value>) -> Result<ContextBudgets, dao_ipc_protocol::RpcError> {
    let Some(value) = value else {
        return Ok(ContextBudgets::default());
    };
    let Some(object) = value.as_object() else {
        return Err(dao_ipc_protocol::RpcError::invalid_params(
            "budgets must be an object",
        ));
    };
    for key in object.keys() {
        if !matches!(key.as_str(), "p0" | "p1" | "p2" | "p3" | "p4") {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "budgets only accepts p0..p4",
            ));
        }
    }
    let parse_one = |key: &str| -> Result<Option<usize>, dao_ipc_protocol::RpcError> {
        match object.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(_)) => {
                let Some(number) = object.get(key).and_then(Value::as_u64) else {
                    return Err(dao_ipc_protocol::RpcError::invalid_params(
                        "budget must be a non-negative integer",
                    ));
                };
                usize::try_from(number)
                    .map(Some)
                    .map_err(|_| dao_ipc_protocol::RpcError::invalid_params("budget out of range"))
            }
            Some(_) => Err(dao_ipc_protocol::RpcError::invalid_params(
                "budget must be a non-negative integer",
            )),
        }
    };
    Ok(ContextBudgets {
        p0: parse_one("p0")?,
        p1: parse_one("p1")?,
        p2: parse_one("p2")?,
        p3: parse_one("p3")?,
        p4: parse_one("p4")?,
    })
}

fn parse_context_request(
    object: &Map<String, Value>,
) -> Result<ContextAssemblyRequest, dao_ipc_protocol::RpcError> {
    let zones = parse_zones(object.get("zones"))?;
    let budgets = parse_budgets(object.get("budgets"))?;
    let max_total_tokens = match object.get("maxTotalTokens") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let Some(number) = value.as_u64() else {
                return Err(dao_ipc_protocol::RpcError::invalid_params(
                    "maxTotalTokens must be a non-negative integer",
                ));
            };
            Some(
                usize::try_from(number)
                    .map_err(|_| dao_ipc_protocol::RpcError::invalid_params("maxTotalTokens out of range"))?,
            )
        }
    };
    Ok(ContextAssemblyRequest {
        zones,
        budgets,
        max_total_tokens,
    })
}

fn context_result_json(result: &dao_memory::context::ContextAssemblyResult) -> Value {
    json!({
        "text": result.text,
        "tokens": result.tokens,
        "withinBudget": result.within_budget,
        "sections": result.sections.iter().map(|section| json!({
            "zone": section.zone.as_str(),
            "stable": section.stable,
            "text": section.text,
            "tokens": section.tokens,
            "budgetTokens": section.budget_tokens,
            "truncated": section.truncated,
            "dropped": section.dropped,
        })).collect::<Vec<_>>(),
    })
}

fn parse_string_array(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Vec<String>, dao_ipc_protocol::RpcError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(text) = item.as_str() else {
                    return Err(dao_ipc_protocol::RpcError::invalid_params(format!(
                        "{key} must be an array of strings"
                    )));
                };
                out.push(text.to_owned());
            }
            Ok(out)
        }
        Some(_) => Err(dao_ipc_protocol::RpcError::invalid_params(format!(
            "{key} must be an array of strings"
        ))),
    }
}

fn parse_wake_trigger(
    params: &Map<String, Value>,
) -> Result<WakeTrigger, dao_ipc_protocol::RpcError> {
    let trigger_value = params.get("trigger");
    let trigger_object = match trigger_value {
        None | Some(Value::Null) => None,
        Some(Value::Object(object)) => Some(object),
        Some(_) => {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "trigger must be an object",
            ));
        }
    };
    let default_now = now_unix_ms();
    let event_object = trigger_object
        .and_then(|object| object.get("event"))
        .and_then(Value::as_object);
    let event = if let Some(object) = event_object {
        let at = match object.get("at") {
            None | Some(Value::Null) => default_now,
            Some(value) => value
                .as_i64()
                .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params("event.at must be an integer"))?,
        };
        WakeEvent {
            channel: object
                .get("channel")
                .and_then(Value::as_str)
                .unwrap_or("user")
                .to_owned(),
            origin: object.get("origin").and_then(Value::as_str).map(str::to_owned),
            object_ids: parse_string_array(object, "objectIds")?,
            terms: parse_string_array(object, "terms")?,
            text: object.get("text").and_then(Value::as_str).map(str::to_owned),
            at,
        }
    } else {
        WakeEvent {
            channel: "user".to_owned(),
            origin: None,
            object_ids: Vec::new(),
            terms: Vec::new(),
            text: None,
            at: default_now,
        }
    };
    let action_terms = match trigger_object {
        Some(object) => parse_string_array(object, "actionTerms")?,
        None => Vec::new(),
    };
    let mut candidates = Vec::new();
    if let Some(object) = trigger_object
        && let Some(value) = object.get("candidates")
    {
        let Some(items) = value.as_array() else {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "trigger.candidates must be an array",
            ));
        };
        for item in items {
            let Some(candidate) = item.as_object() else {
                return Err(dao_ipc_protocol::RpcError::invalid_params(
                    "candidate must be an object",
                ));
            };
            let memory_id = candidate
                .get("memoryId")
                .and_then(Value::as_str)
                .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params("candidate.memoryId required"))?;
            let revision_id = candidate
                .get("revisionId")
                .and_then(Value::as_str)
                .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params("candidate.revisionId required"))?;
            let kind = candidate
                .get("kind")
                .and_then(Value::as_str)
                .and_then(RecordKind::parse)
                .unwrap_or(RecordKind::Observation);
            let object_id = candidate
                .get("objectId")
                .and_then(Value::as_str)
                .unwrap_or("subject")
                .to_owned();
            let facet = candidate
                .get("facet")
                .and_then(Value::as_str)
                .unwrap_or("facet")
                .to_owned();
            let observed_at = candidate
                .get("observedAt")
                .and_then(Value::as_i64)
                .unwrap_or(event.at);
            let authority = candidate
                .get("authority")
                .and_then(Value::as_str)
                .unwrap_or("authoritative")
                .to_owned();
            let mut built = CandidateFacet::new(
                memory_id,
                revision_id,
                kind,
                object_id,
                facet,
                observed_at,
                authority,
            );
            built.valid_from = candidate.get("validFrom").and_then(Value::as_i64);
            built.valid_to = candidate.get("validTo").and_then(Value::as_i64);
            built.conflict = candidate.get("conflict").and_then(Value::as_bool);
            built.knower_id = candidate.get("knowerId").and_then(Value::as_str).map(str::to_owned);
            built.knower_type = candidate.get("knowerType").and_then(Value::as_str).map(str::to_owned);
            built.source_refs = match candidate.get("sourceRefs") {
                None | Some(Value::Null) => None,
                Some(Value::Array(items)) => Some(
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                ),
                Some(_) => {
                    return Err(dao_ipc_protocol::RpcError::invalid_params(
                        "candidate.sourceRefs must be an array of strings",
                    ));
                }
            };
            built.preview = candidate.get("preview").and_then(Value::as_str).map(str::to_owned);
            candidates.push(built);
        }
    }
    Ok(WakeTrigger {
        event,
        action_terms,
        candidates,
    })
}

fn awaken_items_json(items: &[dao_memory::AwakenedItem]) -> Value {
    json!({
        "items": items.iter().map(|item| json!({
            "memoryId": item.memory_id,
            "revisionId": item.revision_id,
            "kind": item.kind.as_str(),
            "objectId": item.object_id,
            "facet": item.facet,
            "rank": item.rank,
            "authority": item.authority,
            "conflict": item.conflict,
            "knowerId": item.knower_id,
            "knowerType": item.knower_type,
            "sourceRefs": item.source_refs,
            "observedAt": item.observed_at,
            "validFrom": item.valid_from,
            "validTo": item.valid_to,
            "preview": item.preview,
        })).collect::<Vec<_>>(),
    })
}

fn grant_json(grant: &dao_memory::MemoryCapabilityGrant) -> Value {
    json!({
        "sessionId": grant.session_id,
        "actions": grant.actions.iter().map(|action| action.as_str()).collect::<Vec<_>>(),
        "updatedAt": grant.updated_at,
    })
}

/// 一次方法调用的上下文。
pub struct CallContext<'a> {
    pub cancelled: &'a AtomicBool,
    pub now_ms: i64,
}

impl SidecarService {
    /// 装配记忆工具注册表与服务。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        memory_config: MemoryCoreConfig,
        store: Box<dyn ToolStore>,
        document: Option<ResolvedConfigDocument>,
        issuer: CapabilityIssuer,
        transport: TransportKind,
        limits: ServiceLimits,
        metrics: Arc<SidecarMetrics>,
    ) -> Result<Self, SidecarError> {
        let registry = MemoryToolRegistry::from_config(
            &memory_config,
            store,
            ToolDependencies::default(),
        )?;
        let memory_service = MemoryService::new(
            memory_config.clone(),
            memory_config.scope.clone(),
            None,
        );
        Ok(Self::from_parts(
            memory_config,
            registry,
            memory_service,
            document,
            issuer,
            transport,
            limits,
            metrics,
        ))
    }

    /// 使用已装配好的注册表与记忆服务构造 sidecar 服务（T-I18 独立形态复用同一协议面）。
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        memory_config: MemoryCoreConfig,
        registry: MemoryToolRegistry,
        memory_service: MemoryService,
        document: Option<ResolvedConfigDocument>,
        issuer: CapabilityIssuer,
        transport: TransportKind,
        limits: ServiceLimits,
        metrics: Arc<SidecarMetrics>,
    ) -> Self {
        let bound_scope = memory_config.scope.clone().unwrap_or_else(default_scope);
        Self {
            memory_config,
            registry,
            memory_service,
            issuer,
            bound_scope,
            document,
            transport,
            limits,
            metrics,
            started_at: Instant::now(),
            started_unix_ms: now_unix_ms(),
            committed_calls: 0,
            issued_capabilities: 0,
        }
    }

    pub fn registry(&self) -> &MemoryToolRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut MemoryToolRegistry {
        &mut self.registry
    }

    pub fn issuer(&self) -> &CapabilityIssuer {
        &self.issuer
    }

    pub fn memory_config(&self) -> &MemoryCoreConfig {
        &self.memory_config
    }

    pub fn bound_scope(&self) -> &Scope {
        &self.bound_scope
    }

    pub fn metrics(&self) -> &Arc<SidecarMetrics> {
        &self.metrics
    }

    pub fn committed_calls(&self) -> u64 {
        self.committed_calls
    }

    pub fn issued_capabilities(&self) -> u64 {
        self.issued_capabilities
    }

    /// `initialize` 结果体。
    pub fn initialize_result(&self) -> Value {
        json!({
            "protocol": dao_ipc_protocol::PROTOCOL_NAME,
            "protocolVersion": PROTOCOL_VERSION,
            "serverVersion": SERVER_VERSION,
            "methods": SIDECAR_METHODS,
            "adrEntries": dao_ipc_protocol::ADR_ENTRY_POINTS,
            "limits": {
                "maxRequestBytes": self.limits.max_request_bytes,
                "maxResponseBytes": self.limits.max_response_bytes,
                "queueCapacity": self.limits.queue_capacity,
                "maxConnections": self.limits.max_connections,
                "requestTimeoutMs": self.limits.request_timeout_ms,
            },
        })
    }

    /// 安全的配置摘要（不含凭据/路径/正文）。
    pub fn config_summary(&self) -> Value {
        let config = &self.memory_config;
        json!({
            "loaded": self.document.is_some(),
            "configVersion": self.document.as_ref().map(|document| document.version),
            "plugins": self.document.as_ref().map(|document| document.plugins.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
            "memory": {
                "enabled": config.enabled,
                "toolsEnabled": config.tools_enabled,
                "capabilityMode": if config.capability_mode_enforced { "enforced" } else { "off" },
                "capabilityDefaultActions": config.capability_default_actions.iter().map(|action| action.as_str()).collect::<Vec<_>>(),
                "topK": config.top_k,
                "halfLifeMs": config.half_life_ms,
                "coldEnabled": config.cold_enabled,
                "coldRecallEnabled": config.cold_recall_enabled,
                "p2Enabled": config.p2_enabled,
                "p2ExpansionTools": config.p2_expansion_tools,
                "forgettingEnabled": config.forgetting_enabled,
                "wakeSemantic": config.wake_semantic,
                "pointerEnabled": config.pointer_enabled,
                "maxExpandedBytes": config.max_expanded_bytes,
            },
        })
    }

    /// `status/get` 结果体。
    pub fn status(&self) -> Value {
        let registry = &self.registry;
        json!({
            "status": "ready",
            "protocol": dao_ipc_protocol::PROTOCOL_NAME,
            "protocolVersion": PROTOCOL_VERSION,
            "serverVersion": SERVER_VERSION,
            "transport": self.transport.as_str(),
            "pid": std::process::id(),
            "uptimeMs": self.started_at.elapsed().as_millis() as u64,
            "startedAt": self.started_unix_ms,
            "scope": canonical_scope(&self.bound_scope),
            "memory": {
                "enabled": self.memory_config.enabled,
                "toolsEnabled": registry.is_tools_enabled(),
                "registeredTools": registry.registered_tool_count(),
                "exposedTools": registry.exposed_tool_count(),
                "p2Enabled": registry.is_p2_enabled(),
                "capabilityEnforced": registry.is_capability_enforced(),
                "capabilityDefaultActions": registry.capability_registry().default_actions().iter().map(|action| action.as_str()).collect::<Vec<_>>(),
            },
            "config": {
                "loaded": self.document.is_some(),
                "configVersion": self.document.as_ref().map(|document| document.version),
            },
            "limits": {
                "maxRequestBytes": self.limits.max_request_bytes,
                "maxResponseBytes": self.limits.max_response_bytes,
                "queueCapacity": self.limits.queue_capacity,
                "maxConnections": self.limits.max_connections,
                "requestTimeoutMs": self.limits.request_timeout_ms,
            },
            "metrics": {
                "activeConnections": self.metrics.active_connections.load(Ordering::Relaxed),
                "acceptedConnections": self.metrics.accepted_connections.load(Ordering::Relaxed),
                "queuedRequests": self.metrics.queued_requests.load(Ordering::Relaxed),
                "completedRequests": self.metrics.completed_requests.load(Ordering::Relaxed),
                "rejectedQueueFull": self.metrics.rejected_queue_full.load(Ordering::Relaxed),
                "rejectedAuth": self.metrics.rejected_auth.load(Ordering::Relaxed),
                "rejectedTimeout": self.metrics.rejected_timeout.load(Ordering::Relaxed),
                "cancelledRequests": self.metrics.cancelled_requests.load(Ordering::Relaxed),
                "committedCalls": self.committed_calls,
                "issuedCapabilities": self.issued_capabilities,
            },
        })
    }

    /// 分发一个已通过 `initialize` 检查的业务方法。
    pub fn dispatch(
        &mut self,
        method: &str,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        match method {
            "status/get" => {
                let _ = params_object(params)?;
                Ok(self.status())
            }
            "config/get" => {
                let _ = params_object(params)?;
                Ok(self.config_summary())
            }
            "capability/issue" => self.handle_issue_capability(params, ctx),
            "recall/assemble_context" => self.handle_assemble_context(params, ctx),
            "recall/awaken" => self.handle_awaken(params, ctx),
            "tools/list" => {
                let _ = params_object(params)?;
                Ok(json!({
                    "tools": self.registry.exposed_tool_schemas(),
                    "registeredCount": self.registry.registered_tool_count(),
                    "exposedCount": self.registry.exposed_tool_count(),
                }))
            }
            "tools/call" => self.handle_tools_call(params, ctx),
            "admin/capability/grant" => self.handle_grant(params, ctx),
            "admin/capability/revoke" => self.handle_revoke(params, ctx),
            "admin/capability/release" => self.handle_release(params, ctx),
            "admin/capability/list" => self.handle_list_grants(params, ctx),
            "admin/capability/check" => self.handle_check_capability(params, ctx),
            "admin/p2/status" => self.handle_p2_status(params, ctx),
            "write_facet" => self.handle_adr(params, KernelEntry::WriteFacet, ctx),
            "assemble_context" => self.handle_adr(params, KernelEntry::AssembleContext, ctx),
            "awaken" => self.handle_adr(params, KernelEntry::Awaken, ctx),
            "check_capability" => self.handle_adr(params, KernelEntry::CheckCapability, ctx),
            _ => Err(dao_ipc_protocol::RpcError::method_not_found(method)),
        }
    }

    fn check_cancelled(&self, ctx: &CallContext<'_>) -> Result<(), dao_ipc_protocol::RpcError> {
        if ctx.cancelled.load(Ordering::SeqCst) {
            self.metrics.cancelled_requests.fetch_add(1, Ordering::Relaxed);
            return Err(dao_ipc_protocol::RpcError::refusal(RefusalCode::CallCancelled));
        }
        Ok(())
    }

    fn handle_issue_capability(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        let object = params_object(params)?;
        let requested_scope = parse_scope_param(object.get("scope"))?;
        let bound = canonical_scope(&self.bound_scope);
        if let Some(scope) = &requested_scope
            && scope != &bound
        {
            return Err(dao_ipc_protocol::RpcError::scope_denied());
        }
        let expires_in_ms = match object.get("expiresInMs") {
            None | Some(Value::Null) => 60_000u64,
            Some(value) => value
                .as_u64()
                .filter(|number| *number >= 1 && *number <= 86_400_000)
                .ok_or_else(|| {
                    dao_ipc_protocol::RpcError::invalid_params(
                        "expiresInMs must be 1..=86400000",
                    )
                })?,
        };
        let expires_at = ctx
            .now_ms
            .saturating_add(expires_in_ms as i64);
        let token = self.issuer.issue(&bound, expires_at);
        self.issued_capabilities += 1;
        Ok(json!({
            "token": token,
            "expiresAt": expires_at,
            "scope": bound,
            "protocolVersion": PROTOCOL_VERSION,
        }))
    }

    fn handle_assemble_context(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let request = parse_context_request(&object)?;
        let result = assemble_context(&request);
        Ok(context_result_json(&result))
    }

    fn handle_awaken(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let trigger = parse_wake_trigger(&object)?;
        let items = self.memory_service.awaken(&trigger);
        Ok(awaken_items_json(&items))
    }

    fn handle_tools_call(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let name = required_string(&object, "name")?;
        let arguments = match object.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(_) => {
                return Err(dao_ipc_protocol::RpcError::invalid_params(
                    "arguments must be an object",
                ));
            }
        };
        let session_id = optional_string(&object, "sessionId")?;
        let stage = optional_string(&object, "stage")?;
        let session = ToolSession::new(session_id.as_deref(), stage.as_deref());
        let result = self
            .registry
            .invoke(&name, &arguments, &session)
            .map_err(map_memory_error)?;
        Ok(json!({
            "content": [{ "type": "text", "text": result.text() }],
            "isError": false,
        }))
    }

    fn handle_grant(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let session_id = required_string(&object, "sessionId")?;
        let raw_actions = object
            .get("actions")
            .and_then(Value::as_array)
            .ok_or_else(|| dao_ipc_protocol::RpcError::invalid_params("actions must be an array"))?;
        let mut actions = Vec::with_capacity(raw_actions.len());
        for item in raw_actions {
            let Some(text) = item.as_str() else {
                return Err(dao_ipc_protocol::RpcError::invalid_params(
                    "actions entries must be strings",
                ));
            };
            let Some(action) = parse_action(text) else {
                return Err(dao_ipc_protocol::RpcError::invalid_params(
                    "actions entries must be read, write or trace",
                ));
            };
            actions.push(action);
        }
        let grant = self
            .registry
            .capability_registry_mut()
            .set(&session_id, &actions)
            .map_err(map_memory_error)?;
        Ok(json!({ "grant": grant_json(&grant) }))
    }

    fn handle_revoke(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let session_id = required_string(&object, "sessionId")?;
        let grant = self
            .registry
            .capability_registry_mut()
            .revoke(&session_id)
            .map_err(map_memory_error)?;
        Ok(json!({ "grant": grant_json(&grant) }))
    }

    fn handle_release(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let session_id = required_string(&object, "sessionId")?;
        let released = self
            .registry
            .capability_registry_mut()
            .release(&session_id);
        Ok(json!({ "released": released }))
    }

    fn handle_list_grants(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let _ = params_object(params)?;
        let grants: Vec<Value> = self
            .registry
            .capability_registry()
            .list()
            .iter()
            .map(grant_json)
            .collect();
        Ok(json!({ "grants": grants }))
    }

    fn handle_check_capability(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let object = params_object(params)?;
        let session_id = required_string(&object, "sessionId")?;
        let action_text = required_string(&object, "action")?;
        let Some(action) = parse_action(&action_text) else {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "action must be read, write or trace",
            ));
        };
        let allowed = self
            .registry
            .capability_registry()
            .allows(&session_id, action);
        Ok(json!({ "allowed": allowed }))
    }

    fn handle_p2_status(
        &mut self,
        params: Option<&Value>,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        self.check_cancelled(ctx)?;
        let _ = params_object(params)?;
        let Some(handlers) = self.registry.handlers() else {
            return Err(dao_ipc_protocol::RpcError::domain("MEMORY_DISABLED", &[]));
        };
        let Some(gate) = handlers.p2_gate() else {
            return Err(dao_ipc_protocol::RpcError::domain("MEMORY_DISABLED", &[]));
        };
        let status = gate.read_p2_status().map_err(map_memory_error)?;
        Ok(json!({
            "contextNodes": status.context_nodes,
            "semanticNodes": status.semantic_nodes,
            "measures": status.measures,
            "scoreHistory": status.score_history,
            "scoreDistributions": status.score_distributions,
            "cognitionProfiles": status.cognition_profiles,
            "decisionSteps": status.decision_steps,
            "feedback": status.feedback,
            "pendingDreams": status.pending_dreams,
            "approvedDreams": status.approved_dreams,
        }))
    }

    fn handle_adr(
        &mut self,
        params: Option<&Value>,
        entry: KernelEntry,
        ctx: &CallContext<'_>,
    ) -> Result<Value, dao_ipc_protocol::RpcError> {
        // 校验顺序：版本/初始化（handler 层）→ 方法/授权 → 参数。
        // 认证前只做宽松提取：畸形 scope/cancelled 不得抢占 ADR-001 拒绝码。
        let object = match params {
            Some(Value::Object(map)) => map.clone(),
            Some(_) | None => Map::new(),
        };
        let token = object.get("token").and_then(Value::as_str);
        let cancelled_hint = matches!(object.get("cancelled"), Some(Value::Bool(true)));
        let scope = object
            .get("scope")
            .and_then(parse_scope_value);
        let call = KernelCallInput {
            id: "rpc",
            entry,
            token,
            scope: scope.as_deref(),
            cancelled: cancelled_hint,
        };
        let claims = authorize_kernel_call(&self.issuer, &call, ctx.now_ms).map_err(|refusal| {
            if refusal == RefusalCode::CallCancelled {
                self.metrics.cancelled_requests.fetch_add(1, Ordering::Relaxed);
            }
            dao_ipc_protocol::RpcError::refusal(refusal)
        })?;
        // 授权通过后再校验参数类型。
        if let Some(cancelled_value) = object.get("cancelled")
            && !cancelled_value.is_boolean()
            && !cancelled_value.is_null()
        {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "cancelled must be a boolean",
            ));
        }
        if let Some(scope_value) = object.get("scope")
            && !scope_value.is_string()
            && !scope_value.is_object()
            && !scope_value.is_null()
        {
            return Err(dao_ipc_protocol::RpcError::invalid_params(
                "scope must be a string or scope object",
            ));
        }
        // 取消信号可能在授权与提交之间到达；提交前再次检查。
        if ctx.cancelled.load(Ordering::SeqCst) {
            self.metrics.cancelled_requests.fetch_add(1, Ordering::Relaxed);
            return Err(dao_ipc_protocol::RpcError::refusal(RefusalCode::CallCancelled));
        }
        match entry {
            KernelEntry::WriteFacet => {
                let body = required_string(&object, "body")?;
                let subject_id = required_string(&object, "subjectId")?;
                let facet_id = required_string(&object, "facetId")?;
                let source_ref = required_string(&object, "sourceRef")?;
                let change_reason = required_string(&object, "changeReason")?;
                let mut args = Map::new();
                args.insert("body".to_owned(), json!(body));
                args.insert("subjectId".to_owned(), json!(subject_id));
                args.insert("facetId".to_owned(), json!(facet_id));
                args.insert("sourceRef".to_owned(), json!(source_ref));
                args.insert("changeReason".to_owned(), json!(change_reason));
                for key in ["objectType", "space", "lang", "subjectLabel", "facetLabel"] {
                    if let Some(value) = object.get(key) {
                        args.insert(key.to_owned(), value.clone());
                    }
                }
                let session_id = optional_string(&object, "sessionId")?;
                let session = ToolSession::new(session_id.as_deref(), None);
                if ctx.cancelled.load(Ordering::SeqCst) {
                    self.metrics.cancelled_requests.fetch_add(1, Ordering::Relaxed);
                    return Err(dao_ipc_protocol::RpcError::refusal(RefusalCode::CallCancelled));
                }
                let result = self
                    .registry
                    .invoke("dao_memory_remember", &Value::Object(args), &session)
                    .map_err(map_memory_error)?;
                self.committed_calls += 1;
                Ok(json!({
                    "ok": true,
                    "entry": entry.as_str(),
                    "tokenId": claims.token_id,
                    "result": result.text(),
                }))
            }
            KernelEntry::AssembleContext => {
                let request = parse_context_request(&object)?;
                let result = assemble_context(&request);
                Ok(json!({
                    "ok": true,
                    "entry": entry.as_str(),
                    "tokenId": claims.token_id,
                    "value": context_result_json(&result),
                }))
            }
            KernelEntry::Awaken => {
                let trigger = parse_wake_trigger(&object)?;
                let items = self.memory_service.awaken(&trigger);
                Ok(json!({
                    "ok": true,
                    "entry": entry.as_str(),
                    "tokenId": claims.token_id,
                    "value": awaken_items_json(&items),
                }))
            }
            KernelEntry::CheckCapability => Ok(json!({
                "ok": true,
                "entry": entry.as_str(),
                "value": {
                    "tokenId": claims.token_id,
                    "expiresAt": claims.expires_at_ms,
                    "scope": claims.scope,
                },
            })),
        }
    }

    /// 解析 scope 对象（供测试/配置使用）。
    pub fn parse_scope(
        value: &Value,
    ) -> Result<Scope, dao_ipc_protocol::RpcError> {
        parse_scope_components(value)
    }
}
