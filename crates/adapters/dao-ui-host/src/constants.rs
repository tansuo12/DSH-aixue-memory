// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! T-C02 冻结常量、配置默认值、上限、固定中文 `changeReason` 串与 30 方法元数据。

use dao_core::cold::utf16_prefix;

/// 宿主配置键 `maxCandidates` 默认值（T-C01 §5.5）。
pub const DEFAULT_MAX_CANDIDATES: i64 = 20;
/// 宿主配置键 `maxMemories` 默认值（T-C01 §5.5）。
pub const DEFAULT_MAX_MEMORIES: i64 = 500;
/// 宿主配置键 `maxBackfillFacets` 默认值（T-C01 §5.5）。
pub const DEFAULT_MAX_BACKFILL_FACETS: i64 = 20;
/// 宿主配置键 `reviewAlertThreshold` 默认值（T-C01 §5.5）。
pub const DEFAULT_REVIEW_ALERT_THRESHOLD: i64 = 5;

/// 宿主配置键 `DEFAULT_MAX_MEMORIES` 的代码常量名（T-C02 §5）。
pub const CONFIG_KEY_MAX_CANDIDATES: &str = "maxCandidates";
/// 宿主配置键名。
pub const CONFIG_KEY_MAX_MEMORIES: &str = "maxMemories";
/// 宿主配置键名。
pub const CONFIG_KEY_MAX_BACKFILL_FACETS: &str = "maxBackfillFacets";
/// 宿主配置键名。
pub const CONFIG_KEY_REVIEW_ALERT_THRESHOLD: &str = "reviewAlertThreshold";

/// 单记忆标签数上限（T-C02 §5）。
pub const TAG_LIMIT: usize = 8;
/// 单标签字符上限（UTF-16 码元，T-C02 §5）。
pub const TAG_MAX_CHARS: usize = 32;
/// `confirmMany` / `rejectMany` 批量 id 上限（T-C02 §5）。
pub const BATCH_LIMIT: usize = 100;
/// 搜索串截断长度（T-C02 §5）。
pub const QUERY_MAX_CHARS: usize = 200;
/// 梦提议摘要上限（T-C02 §5）。
pub const DREAM_SUMMARY_MAX_CHARS: usize = 512;
/// 梦提议来源修订条数上限（T-C02 §5）。
pub const DREAM_SOURCES_MAX: usize = 32;
/// 梦提议单来源 id 上限（T-C02 §5）。
pub const DREAM_SOURCE_MAX_CHARS: usize = 256;
/// 经验反馈主体上限（T-C02 §5）。
pub const FEEDBACK_SUBJECT_MAX_CHARS: usize = 128;
/// 经验反馈正文上限（T-C02 §5）。
pub const FEEDBACK_BODY_MAX_CHARS: usize = 1024;

/// `reject(memoryId)` 持久化固定文案（T-C02 §4，逐字节冻结）。
pub const CHANGE_REASON_REJECT: &str = "用户在 DAO 记忆面板驳回候选";
/// `rejectMany(ids)` 持久化固定文案（T-C02 §4，逐字节冻结）。
pub const CHANGE_REASON_REJECT_MANY: &str = "用户在 DAO 记忆面板批量驳回候选";
/// `deleteMemory(memoryId)` 持久化固定文案（T-C02 §4，逐字节冻结）。
pub const CHANGE_REASON_DELETE: &str = "用户在 DAO 记忆管理中删除记忆";
/// `deleteMany(ids)` 持久化固定文案（T-C02 §4，逐字节冻结）。
pub const CHANGE_REASON_DELETE_MANY: &str = "用户在 DAO 记忆管理中批量删除记忆";
/// 标签改写固定前缀（全角冒号，T-C02 §4，逐字节冻结）。
pub const TAG_MANAGEMENT_PREFIX: &str = "标签管理：";
/// 标签改写 `changeReason` 的截断上限（UTF-16 码元，T-C02 §4）。
pub const TAG_MANAGEMENT_MAX_CHARS: usize = 256;

/// 4 条整串 + 1 条模板前缀（模板前缀见 [`TAG_MANAGEMENT_PREFIX`]）。
pub const UI_FIXED_CHANGE_REASONS: [&str; 4] = [
    CHANGE_REASON_REJECT,
    CHANGE_REASON_REJECT_MANY,
    CHANGE_REASON_DELETE,
    CHANGE_REASON_DELETE_MANY,
];

/// 生成标签改写 `changeReason`：`标签管理：{source}`，按 UTF-16 截断到 256 码元。
pub fn tag_management_reason(source: &str) -> String {
    let full = format!("{TAG_MANAGEMENT_PREFIX}{source}");
    utf16_prefix(&full, TAG_MANAGEMENT_MAX_CHARS).to_owned()
}

/// 一个 UI Remote 方法的元数据（位置参数顺序与显式尾参契约）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiMethodSpec {
    /// Remote 方法名（与 `daoMemoryPanel` 上的方法名一致）。
    pub name: &'static str,
    /// 是否需要已绑定 scope（4 个方法免 scope）。
    pub requires_scope: bool,
    /// 位置参数总数（可选尾参也必须显式占位）。
    pub arity: usize,
    /// 尾部可选参数个数（用于契约核对，不得省略尾参）。
    pub optional_tail: usize,
}

/// 30 个 Remote 方法全集（顺序与 T-C02 §4 表格一致）。
pub const UI_METHODS: [UiMethodSpec; 30] = [
    UiMethodSpec { name: "list", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "memories", requires_scope: true, arity: 4, optional_tail: 4 },
    UiMethodSpec { name: "tags", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "runtimeInfo", requires_scope: false, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "rebuildVectorIndex", requires_scope: false, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "testEmbedding", requires_scope: false, arity: 1, optional_tail: 1 },
    UiMethodSpec { name: "confirm", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "reject", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "confirmMany", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "rejectMany", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "aliases", requires_scope: true, arity: 2, optional_tail: 0 },
    UiMethodSpec { name: "retireAlias", requires_scope: true, arity: 3, optional_tail: 0 },
    UiMethodSpec { name: "backfillAliases", requires_scope: true, arity: 2, optional_tail: 1 },
    UiMethodSpec { name: "wakeTelemetry", requires_scope: false, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "reviewAlert", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "forgettingProposals", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "confirmForgetting", requires_scope: true, arity: 2, optional_tail: 1 },
    UiMethodSpec { name: "dismissForgetting", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "p2Status", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "p2DreamProposals", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "proposeP2Dream", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "decideP2Dream", requires_scope: true, arity: 2, optional_tail: 0 },
    UiMethodSpec { name: "recordP2Feedback", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "runP2Maintenance", requires_scope: true, arity: 0, optional_tail: 0 },
    UiMethodSpec { name: "create", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "update", requires_scope: true, arity: 2, optional_tail: 0 },
    UiMethodSpec { name: "deleteMemory", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "deleteMany", requires_scope: true, arity: 1, optional_tail: 0 },
    UiMethodSpec { name: "renameTag", requires_scope: true, arity: 2, optional_tail: 0 },
    UiMethodSpec { name: "deleteTag", requires_scope: true, arity: 1, optional_tail: 0 },
];

/// 按名称查找方法元数据。
pub fn ui_method_spec(name: &str) -> Option<&'static UiMethodSpec> {
    UI_METHODS.iter().find(|spec| spec.name == name)
}

/// 30 个方法名（顺序即 T-C02 §4）。
pub const UI_METHOD_NAMES: [&str; 30] = [
    "list",
    "memories",
    "tags",
    "runtimeInfo",
    "rebuildVectorIndex",
    "testEmbedding",
    "confirm",
    "reject",
    "confirmMany",
    "rejectMany",
    "aliases",
    "retireAlias",
    "backfillAliases",
    "wakeTelemetry",
    "reviewAlert",
    "forgettingProposals",
    "confirmForgetting",
    "dismissForgetting",
    "p2Status",
    "p2DreamProposals",
    "proposeP2Dream",
    "decideP2Dream",
    "recordP2Feedback",
    "runP2Maintenance",
    "create",
    "update",
    "deleteMemory",
    "deleteMany",
    "renameTag",
    "deleteTag",
];

/// 4 个免 scope 方法名（T-C02 §4）。
pub const UI_NO_SCOPE_METHODS: [&str; 4] = [
    "runtimeInfo",
    "rebuildVectorIndex",
    "testEmbedding",
    "wakeTelemetry",
];
