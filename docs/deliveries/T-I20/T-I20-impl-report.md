# T-I20 — Rust 侧 UI 宿主契约与管理面实现报告

| 项 | 值 |
|---|---|
| 任务 | T-I20（Rust 侧 UI 宿主契约与管理面） |
| 责任角色 | DSH-DAO 后端（dsh-backend） |
| 日期 | 2026-12-20（Asia/Shanghai） |
| 基线 | `main` `cc33633`（`docs: 补齐外部历史标记并刷新 SECURITY 当前快照（T-G18R 复核修复）`） |
| 功能分支 | `trae/agent-i20-ui-host`（仅在该分支提交；未合并 main、未改 main） |
| 唯一主交付物 | 功能分支（新增 crate `crates/adapters/dao-ui-host`、测试与本报告） |
| 状态声明 | 实现者自检完成；**未经独立验证（T-V20）与用户实测，不得声称“可用”** |

**结论**：新增独立 crate `dao-ui-host`（9 个 workspace 成员），按 T-C02 冻结面实现 30 个 UI Remote 方法、47 个具名 wire 类型、双层信封、**版本化 DTO/RPC 字段与兼容协商**、5 条固定中文串（4 整串 + 1 模板前缀）、4 个宿主配置键（默认值/校验派生自 `dao-config` schema）与 9 个上限常量、4 个 UI 本地错误码类型；不修改 `SIDECAR_METHODS`（22 方法）、既有 crate 业务语义与 MCP 契约；不新增外部依赖（仅复用工作区既有 `serde_json` 与内部 crate），并已删除未使用的 `dao-ipc-protocol` 依赖。新增 **5 个测试套件 / 49 个测试**（`constants_and_envelopes` 7、`methods` 36、`wire_types` 6，另含 0 测试的 lib/doc 套件），全 workspace `cargo test --workspace --locked` 为 **79 suites / 568 passed / 0 failed / 1 ignored**，`cargo check` 0 warning；三项门禁 PASS。**TS Host Remote、React UI/五标签/设置页/locale、6 spec 118 用例、独立形态最小客户端与本地 RPC 仍不在本仓库**（外部依赖，见 §8，GAP-T-I20-01）；**DEC-03 已按 T-B03 O-B03-01 两层结构实现并澄清口径**（见 §4.2）。

---

## 1. 变更范围

| 文件/路径 | 变更 |
|---|---|
| `Cargo.toml` | workspace members 增加 `crates/adapters/dao-ui-host` |
| `Cargo.lock` | 仅新增 `dao-ui-host` 工作区包及其 3 条内部依赖边（`dao-config`/`dao-core`/`dao-memory`；已移除未使用的 `dao-ipc-protocol`；零新增外部 crate） |
| `crates/adapters/dao-ui-host/Cargo.toml` | 新 crate 清单（MIT、edition 2024、rust-version 1.100.1、`publish=false`） |
| `crates/adapters/dao-ui-host/src/lib.rs` | crate 根（`#![forbid(unsafe_code)]`）与导出 |
| `crates/adapters/dao-ui-host/src/constants.rs` | 配置默认值、上限、固定中文串、30 方法元数据 |
| `crates/adapters/dao-ui-host/src/config.rs` | 4 个配置键校验与错误消息 |
| `crates/adapters/dao-ui-host/src/error.rs` | 4 个 UI 本地码类型与错误透传 |
| `crates/adapters/dao-ui-host/src/envelope.rs` | 外层 `RemoteResult` 信封 |
| `crates/adapters/dao-ui-host/src/wire.rs` | 47 个具名 wire 类型与 JSON 形状 |
| `crates/adapters/dao-ui-host/src/host.rs` | 宿主装配（账本/遗忘/P2/遥测/向量/embedding 接缝） |
| `crates/adapters/dao-ui-host/src/methods.rs` | 30 个方法实现 |
| `crates/adapters/dao-ui-host/src/dispatch.rs` | 位置参数分发（显式尾参）、双层信封出口与 `invoke_rpc`/`invoke_rpc_json` 版本化入口 |
| `crates/adapters/dao-ui-host/src/version.rs` | 版本化 UI RPC 请求 DTO（`protocolVersion`/`apiVersion`）、协商与握手 DTO |
| `crates/adapters/dao-ui-host/tests/**` | 49 个测试与公共夹具 |
| `docs/deliveries/T-I20/T-I20-impl-report.md` | 本报告 |

未修改任何既有 crate 的 `src/`、`dao-ipc-protocol::SIDECAR_METHODS`、`dao-memory`/`dao-core`/`dao-config`/`dao-substrate` 行为、sidecar/standalone/MCP 契约；未新增 npm 依赖；未写入密钥、`.env*`、个人数据或未脱敏日志；所有新 `.rs` 文件带 SPDX 头。

---

## 2. 30 个 Remote 方法映射与实现状态

入口：`UiHost::invoke(method, &[Value])`（负载层）、`UiHost::invoke_params(method, &Value)`、`UiHost::invoke_remote(method, &[Value])`（外层信封）、以及同名 Rust 强类型方法（`list`、`memories`、…）。位置参数个数必须等于 `UI_METHODS[].arity`（可选尾参也须显式占位）。

| # | 方法 | scope | 参数（显式尾参） | 实现状态 | 数据通道/语义 | 测试（`tests/methods.rs` 等） |
|---:|---|---|---|---|---|---|
| 1 | `list()` | 需 | 0 | 已实现 | 账本 `Candidate` + `Review` 根各限 `maxCandidates`，先候选后评审；`preview_of_value` 投影 | `list_maps_candidates_then_review_with_limit_and_shape`、`list_refuses_when_scope_unbound` |
| 2 | `memories(query?, tag?, limit?, offset?)` | 需 | 4（尾 4 可选） | 已实现 | 先分页后过滤；`total` 过滤后本页、`hasMore` 过滤前页满；query 小写包含（200 截断）、tag 精确匹配 | `memories_pagination_filter_and_has_more_frozen_semantics`、`memories_refuses_unbound_scope` |
| 3 | `tags()` | 需 | 0 | 已实现 | 活动第一页（`maxMemories`）+ 候选第一页（`maxCandidates`）聚合；count 降序、同数标签升序 | `tags_aggregate_active_and_candidates_sorted` |
| 4 | `runtimeInfo()` | **免** | 0 | 已实现 | 宿主注入的 `started_at` + `ResolvedEmbeddingConfig` 安全投影（`safe_base_url`，不含凭据） | `runtime_info_reports_identity_and_safe_embedding_route_without_scope`、`runtime_info_without_embedding_is_disabled` |
| 5 | `rebuildVectorIndex()` | **免** | 0 | 已实现 | 注入的 `VectorIndex` / `AliasVectorIndex` 清空并返回计数；缺句柄返回 `MEMORY_VECTOR_INDEX_UNAVAILABLE` | `rebuild_vector_index_clears_and_counts_without_touching_memories`、`rebuild_vector_index_without_handle_returns_local_code` |
| 6 | `testEmbedding(draft?)` | **免** | 1（可选） | 已实现 | 16 字段草稿解析 → `resolve_embedding_config` → `EmbeddingClient::probe`；模型列表失败保留成功探针；失败返回 `{ok:false,code,message?}` | `test_embedding_*`（5 个用例） |
| 7 | `confirm(memoryId)` | 需 | 1 | 已实现 | 候选/评审根 `compare_and_set_root` 置 `active`（generation+1）；非候选 `MEMORY_CONFLICT` | `confirm_candidate_and_errors` |
| 8 | `reject(memoryId)` | 需 | 1 | 已实现 | `mark_erasure` + `purge_erasure`，reason=`用户在 DAO 记忆面板驳回候选` | `reject_candidate_persists_fixed_reason` |
| 9 | `confirmMany(ids)` | 需 | 1 | 已实现 | `BATCH_LIMIT=100`；逐项确认、单项失败不中止 | `confirm_many_batch_limit_and_item_failures` |
| 10 | `rejectMany(ids)` | 需 | 1 | 已实现 | `BATCH_LIMIT=100`；固定 reason=`用户在 DAO 记忆面板批量驳回候选` | `reject_many_batch_limit_fixed_reason_and_item_failures` |
| 11 | `aliases(subjectId, facetId)` | 需 | 2 | 已实现 | `Ledger::list_aliases`（排除 retired）；`AliasRecord → AliasView`；空句柄 `MEMORY_INPUT_INVALID` | `aliases_maps_rows_and_validates_handles`、`aliases_refuses_unbound_scope` |
| 12 | `retireAlias(subjectId, facetId, text)` | 需 | 3 | 已实现 | 同规范化形式整行置 `Retired`（`put_alias` 替换），返回退役行数；清理注入的别名向量缓存 | `retire_alias_retires_normalized_rows_and_counts` |
| 13 | `backfillAliases(langs, limit?)` | 需 | 2（尾 1 可选） | 已实现（依赖 completion 注入） | 上限 `min(limit, maxBackfillFacets)`；复用 `backfill_facet_aliases`；**未注入宿主 completion 路由时返回 `MEMORY_RUNTIME_UNAVAILABLE`（GAP-I20-01）** | `backfill_aliases_requires_completion_and_respects_facet_limit` |
| 14 | `wakeTelemetry()` | **免** | 0 | 已实现 | 注入的 `WakeTelemetry` 只投影 `wakes/fallbackRate/embeddingCalls`；未接线 `MEMORY_TELEMETRY_DISABLED` | `wake_telemetry_reports_projection_and_disabled_code` |
| 15 | `reviewAlert()` | 需 | 0 | 已实现 | `listReview` 截断到 `maxCandidates`；`count >= threshold` 告警 | `review_alert_counts_truncates_and_thresholds` |
| 16 | `forgettingProposals()` | 需 | 0 | 已实现 | `ForgettingProposalAdmin::list_forgetting_proposals(Some(scope))` | `forgetting_proposals_list_and_compress_confirmation` |
| 17 | `confirmForgetting(proposalId, consent?)` | 需 | 2（尾 1 可选） | 已实现 | 仅 `consent === true` 透传；压缩写新 revision，需同意项无同意返回 `MEMORY_CONSENT_REQUIRED` | `forgetting_proposals_list_and_compress_confirmation`、`forgetting_consent_gate_dismiss_and_errors`、`parameter_order_and_consent_strict_true` |
| 18 | `dismissForgetting(proposalId)` | 需 | 1 | 已实现 | 丢弃提议不动记忆；未知/越 scope 返回 `MEMORY_NOT_FOUND` | `forgetting_consent_gate_dismiss_and_errors` |
| 19 | `p2Status()` | 需 | 0 | 已实现 | `P2Gate::read_p2_status` → 10 项 camelCase | `p2_status_dreams_feedback_and_maintenance`、`p2_disabled_returns_memory_disabled_and_unbound_scope_wins` |
| 20 | `p2DreamProposals()` | 需 | 0 | 已实现 | `P2Gate::list_dream_proposals` | 同上 |
| 21 | `proposeP2Dream(input)` | 需 | 1 | 已实现 | `P2DreamDraft` 解析 + `P2Gate::propose_dream`（512/32/256 校验） | 同上 |
| 22 | `decideP2Dream(proposalId, decision)` | 需 | 2 | 已实现 | `approve|approved` / `reject|rejected` 解析；未知/非 pending 透传 `MEMORY_NOT_FOUND` | 同上 |
| 23 | `recordP2Feedback(input)` | 需 | 1 | 已实现 | `P2FeedbackDraft` + `P2Gate::record_experience_feedback`（128/1024 校验） | 同上 |
| 24 | `runP2Maintenance()` | 需 | 0 | 已实现 | `P2Gate::run_p2_maintenance(None)` → `ran/skipped/failed` | 同上 |
| 25 | `create(draft)` | 需 | 1 | 已实现 | 固定写入语义（authority/sourceRefs/producer/producerVersion/observedAt/contentHash/memoryId）；标签规范化（trim/去重/≤8/≤32） | `create_writes_contract_metadata_and_validates_draft` |
| 26 | `update(memoryId, draft)` | 需 | 2 | 已实现 | 保留头版本其余字段；kind/authority/sourceRefs/tags 重写；observedAt 沿用；值未变沿用 contentHash；非 active `MEMORY_CONFLICT` | `update_keeps_head_fields_retains_hash_and_rejects_candidates` |
| 27 | `deleteMemory(memoryId)` | 需 | 1 | 已实现 | erase，固定 reason=`用户在 DAO 记忆管理中删除记忆`；不存在 `MEMORY_NOT_FOUND` | `delete_memory_and_delete_many_with_fixed_reasons_and_limits` |
| 28 | `deleteMany(ids)` | 需 | 1 | 已实现 | 上限 `maxMemories`；固定 reason=`用户在 DAO 记忆管理中批量删除记忆`；逐项结果 | 同上 |
| 29 | `renameTag(from, to)` | 需 | 2 | 已实现 | 跨 active 与 candidate 改写；候选走 `commit_revision(rootStatus=candidate)` 不确认；`from===to` 返回 `{updated:0,failed:[]}`；reason=`标签管理：{from}`（截断 256） | `rename_and_delete_tag_rewrite_active_and_candidate_without_confirming` |
| 30 | `deleteTag(tag)` | 需 | 1 | 已实现 | 同上删除标签；reason=`标签管理：{tag}`（截断 256） | 同上 |

补充已覆盖的冻结语义：
- **scope 矩阵**：4 免 scope（`runtimeInfo`、`rebuildVectorIndex`、`testEmbedding`、`wakeTelemetry`）/26 需 scope；`all_30_methods_scope_matrix` 逐方法断言未绑定一律 `{"ok":false,"code":"MEMORY_SCOPE_UNBOUND"}`。
- **参数顺序与显式尾参**：`explicit_trailing_parameters_and_envelopes` 断言 `memories` 缺尾参、`confirmForgetting` 缺 consent、`backfillAliases` 缺 limit、`testEmbedding` 缺 draft 均为 `MEMORY_INPUT_INVALID`；`parameter_order_and_consent_strict_true` 断言句柄顺序与 `consent` 仅布尔 `true` 透传。
- **批量上限**：`confirmMany`/`rejectMany` 101 → `MEMORY_INPUT_INVALID`；`deleteMany` 超过 `maxMemories` → `MEMORY_INPUT_INVALID`；`readIds` trim 判空、保留原始 id（`" spaced "` 原样回显）、单 id ≤256。
- **`EmbeddingTestResult` 特殊分支**：无服务/草稿 `{"ok":false,"code":"EMBEDDING_DISABLED"}`（无 message）；非法草稿 `EMBEDDING_CONFIG_INVALID` + message；成功 `{ok:true,dimensions,model,models}`；模型列表失败保留成功且 `models:[]`；探测失败 `{ok:false,code:"EMBEDDING_REQUEST_FAILED",message}`。
- **分页/过滤/`hasMore` 冻结**：`total` 为过滤后本页数，`hasMore` 为过滤前页满（含 `hasMore:true` 且 `total` 小于页大小的冻结现状）；`limit` 非安全整数/≤0 回落 `maxMemories`，`offset` 非法回落 0。

---

## 3. 47 个 wire 类型清单

全部落在 `crates/adapters/dao-ui-host/src/wire.rs`，`WIRE_TYPE_NAMES` 常量按 T-C02 §3.1 顺序列出 47 项；`tests/wire_types.rs` 断言 47 项唯一、22 interface 名称存在、全部类型 JSON 形状与联合成功/拒绝分支。

| # | 类型 | 种类 | 实现 | # | 类型 | 种类 | 实现 |
|---:|---|---|---|---|---:|---|---|---|
| 1 | `WakeTelemetryView` | interface | struct | 25 | `AliasRetireResult` | type | enum |
| 2 | `MemoryValue` | type（5 分支） | enum | 26 | `AliasBackfillResult` | type | enum |
| 3 | `CandidateView` | interface | struct | 27 | `ReviewAlert` | interface | struct |
| 4 | `MemoryView` | interface | struct | 28 | `ReviewAlertResult` | type | enum |
| 5 | `MemoryDraft` | interface | struct | 29 | `WakeTelemetryResult` | type | enum |
| 6 | `PanelRefusal` | interface | struct | 30 | `ForgettingProposalView` | interface | struct |
| 7 | `CandidateList` | type | enum | 31 | `ForgettingProposalList` | type | enum |
| 8 | `ConfirmResult` | type | enum | 32 | `ForgettingConfirmationValue` | interface | struct |
| 9 | `VectorIndexRebuildResult` | type | enum | 33 | `ForgettingConfirmResult` | type | enum |
| 10 | `RuntimeEmbedding` | interface | struct | 34 | `ForgettingDismissResult` | type | enum |
| 11 | `RuntimeInfoResult` | type | enum | 35 | `P2StatusView` | interface | struct |
| 12 | `MemoryPage` | interface | struct | 36 | `P2StatusResult` | type | enum |
| 13 | `MemoryList` | type | enum | 37 | `DreamProposalView` | interface | struct |
| 14 | `MemoryMutation` | interface | struct | 38 | `P2DreamList` | type | enum |
| 15 | `MemoryMutationResult` | type | enum | 39 | `P2DreamResult` | type | enum |
| 16 | `EmbeddingTestResult` | type | enum | 40 | `P2DreamDraft` | interface | struct |
| 17 | `EmbeddingTestDraft` | interface | struct | 41 | `ExperienceFeedbackKindView` | type（5 字面量） | enum |
| 18 | `BatchItemResult` | interface | struct | 42 | `P2FeedbackDraft` | interface | struct |
| 19 | `BatchResult` | type | enum | 43 | `ExperienceFeedbackView` | interface | struct |
| 20 | `TagCount` | interface | struct | 44 | `P2FeedbackResult` | type | enum |
| 21 | `TagList` | type | enum | 45 | `P2MaintenanceOutcomeView` | interface | struct |
| 22 | `TagMutationOutcome` | interface | struct | 46 | `P2MaintenanceResult` | type | enum |
| 23 | `AliasView` | interface | struct | 47 | `TagMutationResult` | type | enum |
| 24 | `AliasList` | type | enum | | | | |

计数：22 interface + 25 type（其中 `MemoryValue` 5 分支判别联合、`ExperienceFeedbackKindView` 5 字面量） = 47。

---

## 4. 版本化 DTO/RPC 与双层信封

### 4.1 版本化 DTO/RPC 字段与协商（GAP-T-I20-01 的 Rust 契约层补齐）

在 `src/version.rs` 与 `src/dispatch.rs` 中补齐版本化、传输无关的 DTO/RPC 字段与兼容协商，**不改变 30 个方法名、参数顺序/显式尾参语义与双层信封**：

- 常量：`UI_PROTOCOL_NAME="dsh-dao-ui"`、`UI_PROTOCOL_VERSION="1.0"`、`UI_RPC_API_VERSION="1.0"`、`UI_SUPPORTED_PROTOCOL_VERSIONS=["1.0"]`（版本值与 sidecar `1.0` 对齐；不依赖 `dao-ipc-protocol` crate）。
- `UiRpcRequest { method, params: Vec<Value>, protocol_version: Option<String>, api_version: Option<String> }`：`from_json` 接受 `method`/`params`/可选 `protocolVersion`/可选 `apiVersion`（拒绝未知字段）；`to_json` 输出 camelCase 字段；`negotiate()` 协商版本。
- `negotiate_protocol_version(Option<&str>)`：匹配 `Some("1.0")` → `Ok("1.0")`；缺失 `None` → 兼容缺省返回当前 `"1.0"`（旧客户端不传版本仍可用）；不匹配 `Some("2.0")`/`Some("")` → `MEMORY_INPUT_INVALID`（不新增稳定码，detail 说明受支持版本）。`negotiate_api_version` 同理。
- `initialize_ui_rpc(Option<&str>)`：握手要求显式 `protocolVersion`（缺失或不受支持均拒绝，与 sidecar `initialize` 一致），返回 `UiInitializeResult { protocol, protocolVersion, apiVersion, supportedProtocolVersions, methods[30] }`。
- `UiHost::invoke_rpc(&UiRpcRequest)` / `invoke_rpc_json(&Value)`：先协商再走既有 30 方法分发，返回原负载层形状（`{ok:true,...}` / `PanelRefusal`）；`invoke_remote` 双层信封形状保持不变。
- 测试：`protocol_and_api_version_negotiation_match_mismatch_missing`（匹配/不匹配/缺失、握手、DTO 往返与非法字段）与 `versioned_rpc_keeps_methods_parameters_and_envelopes`（版本化调用与 `invoke` 结果一致、缺失版本兼容、版本/API 不匹配拒绝、双层信封与 30 方法不变）。

### 4.2 双层信封与 DEC-03

- **负载层（方法返回值）**：成功 `{ok:true,...}`（`value` 包裹或字段顶层展开，按 T-C02 §3.2 逐类型形状）；拒绝 `PanelRefusal {ok:false,code}`。`UiHost::invoke` 输出负载层。
- **外层（`RemoteResult`）**：`{ok:true,value:<负载层>}` 或 `{ok:false,error:{code}}`（`RemoteError {code}`）。`UiHost::invoke_remote` 对已投递方法返回 `{ok:true,value:<payload>}`（负载内可为 `PanelRefusal`）；未知方法/参数个数错误返回 `{ok:false,error:{code}}`。
- **DEC-03 口径（按 T-B03 O-B03-01 澄清）**：T-C02 `:91`/§2/§4 的 `{ok:false,code}` 为 DAO 负载层（`PanelRefusal`），`:468`/§12 的 `{ok:false,error:{code}}` 为外层 `RemoteResult`；T-B03 O-B03-01 已明确两者是两层结构、不矛盾、非缺陷、无修复动作。本实现按该分层同时支持两种形状，测试 `envelope_layers_support_both_failure_shapes` 与 `explicit_trailing_parameters_and_envelopes` 均覆盖；如用户/契约所有者后续要求统一为单层，可在不改 30 方法语义的前提下按独立任务调整出口映射（DEC-03 仅登记为口径确认项，不阻塞）。

---

## 5. 固定中文串、配置与上限、错误码

### 5.1 5 条固定中文串（逐字节）

| 用途 | 常量 | 值 |
|---|---|---|
| `reject` | `CHANGE_REASON_REJECT` | `用户在 DAO 记忆面板驳回候选` |
| `rejectMany` | `CHANGE_REASON_REJECT_MANY` | `用户在 DAO 记忆面板批量驳回候选` |
| `deleteMemory` | `CHANGE_REASON_DELETE` | `用户在 DAO 记忆管理中删除记忆` |
| `deleteMany` | `CHANGE_REASON_DELETE_MANY` | `用户在 DAO 记忆管理中批量删除记忆` |
| 标签改写前缀 | `TAG_MANAGEMENT_PREFIX` | `标签管理：`（全角冒号 `：`，U+FF1A） |

`tag_management_reason(source)` 生成 `标签管理：{source}` 并按 UTF-16 截断到 256 码元（`TAG_MANAGEMENT_MAX_CHARS`）。测试 `fixed_chinese_strings_are_byte_exact` 逐字节断言 5 条串与截断边界；`reject_candidate_persists_fixed_reason`、`reject_many_*`、`delete_memory_and_delete_many_*`、`rename_and_delete_tag_*` 断言实际落盘 `changeReason`/erasure rule reason。

### 5.2 4 个配置键与 9 个上限常量

- 默认值单一来源：`UiPanelConfig::default` / `from_json` 缺省键直接复用 `dao_config::plugins::CLIENT_UI_DAO_MEMORY_FIELDS` 的字段默认值（唯一权威为 T-C01 §5.5），本 crate 不再重复定义默认值数字。
- 构造期校验单一来源：`from_json` 调用 `dao_config::schema::validate_object` 执行类型/正安全整数/范围校验，`new` 委托 `from_json`；非法值返回逐字 `dao-memory-panel: <key> must be a positive integer`；未知键按仓库严格配置口径拒绝（`dao-memory-panel: <key> is not a supported configuration key`）。
- 上限常量：`TAG_LIMIT=8`、`TAG_MAX_CHARS=32`、`BATCH_LIMIT=100`、`QUERY_MAX_CHARS=200`、`DREAM_SUMMARY_MAX_CHARS=512`、`DREAM_SOURCES_MAX=32`、`DREAM_SOURCE_MAX_CHARS=256`、`FEEDBACK_SUBJECT_MAX_CHARS=128`、`FEEDBACK_BODY_MAX_CHARS=1024`；`DEFAULT_MAX_MEMORIES` 由 `dao-config` schema 默认值提供（T-C01 §5.5）。
- 行为：`list`/`reviewAlert` 用 `maxCandidates`；`memories` 页大小与 `deleteMany` 批量上限用 `maxMemories`；`backfillAliases` 用 `maxBackfillFacets`；`reviewAlert` 阈值用 `reviewAlertThreshold`。测试 `config_defaults_and_validation_messages`、`limits_match_contract_constants` 与各方法用例覆盖。

### 5.3 错误码

- 4 个 UI 本地错误码落为类型 `UiLocalErrorCode`：`MEMORY_SCOPE_UNBOUND`、`MEMORY_PANEL_UNAVAILABLE`、`MEMORY_TELEMETRY_DISABLED`、`MEMORY_VECTOR_INDEX_UNAVAILABLE`。
- `UiErrorCode` 支持本地码、既有 `MemoryErrorCode`、既有 `EmbeddingErrorCode` 与既有词汇透传 `Raw(&'static str)`（如 `MEMORY_RUNTIME_UNAVAILABLE`）；**未新增任何稳定错误码**。
- 既有码透传：`MEMORY_INPUT_INVALID`、`MEMORY_NOT_FOUND`、`MEMORY_CONFLICT`、`MEMORY_DISABLED`、`MEMORY_CONSENT_REQUIRED`、`MEMORY_STORE_QUARANTINED`、`MEMORY_SCOPE_DENIED` 等；embedding 错误映射到 `EMBEDDING_*`（配置错误归并 `EMBEDDING_CONFIG_INVALID`，探针透传 provider 码）。
- **治理 `violations` 边界**：T-C02 `PanelRefusal` 仅含 `ok:false` 与 `code`，因此 `violations` 不进入 UI wire 输出（`UiError` 不再持有/透出 `violations` 字段）；治理拒绝仅通过 `code` 表达，诊断 `detail` 仅内部保留，避免与契约字段不符。

---

## 6. Gaps、假设与风险

| 编号 | 内容 | 处理 |
|---|---|---|
| GAP-I20-01 | `backfillAliases` 需要宿主 LLM completion 路由（`AliasBackfillInput.completion`），T-I19 宿主接线尚未存在 | 已实现完整编排与可注入接缝（`UiHostParts.backfill_completion`）；未注入时返回既有词汇 Raw 码 `MEMORY_RUNTIME_UNAVAILABLE`（`UiError` 承载），不伪装成功 |
| GAP-I20-02 | 现有 `AssembledRuntime`/sidecar 未暴露 resolved embedding 配置、向量/别名索引、遥测与 P2 管理句柄（T-I19P GAP-04） | `UiHostParts` 接受注入；缺省分别返回 `EMBEDDING_DISABLED`/`MEMORY_VECTOR_INDEX_UNAVAILABLE`/`MEMORY_TELEMETRY_DISABLED`/disabled `RuntimeEmbedding`；T-I19/T-I21 装配时须传入 |
| GAP-I20-03 | `tags()` 同数排序使用 Rust 字典序近似 JS `localeCompare` | 契约允许的跨语言风险点；测试覆盖 ASCII 排序；如需精确 `localeCompare` 需契约裁定与 ICU 等价实现 |
| GAP-I20-04 | `contentHash=sha256(JSON.stringify(value))` 键序（T-I19P GAP-08 / DEC-09） | 采用固定字段序规范化（`{"type":...}` 顺序与 TS 对象字面量一致），测试硬编码 golden hash；**DEC-09 仍待裁定**，跨语言 golden 需在历史非官方 TS 包快照可用时复核 【外部历史】 |
| GAP-I20-05 | 未冻结细节的合理默认：`decideP2Dream` 接受 `approve|approved|reject|rejected`；`renameTag` 的模板 `source` 取 `from`、`deleteTag` 取 `tag`；`AliasView.kind` 映射 `pref→preferred/alt→alternative/translit→transliteration/hidden→hidden`；`P2TaskKind` 使用既有 kebab 串（`distribution-recalc` 等）；`confirmForgetting` 透传 `MEMORY_CONSENT_REQUIRED` | 均在实现与测试中显式固定；待历史非官方 TS 包快照/契约澄清后如不一致再按独立任务调整 【外部历史】 |
| GAP-I20-06 | `testEmbedding` 草稿 `apiKey` 内联字面量按 T-I16 安全口径拒绝（仅接受 `env:`/`credential:` 引用或 `apiKeyEnv`），返回 `EMBEDDING_CONFIG_INVALID` 且不回显值 | 已实现与测试；若 UI 需要内联临时凭据，须先修订 T-I16 安全口径 |
| GAP-I20-07 / GAP-T-I20-01 | **范围缺口披露**：TS Host Remote（`daoMemoryPanel` 30 方法桥接）、React UI/五标签/设置页、locale 162/156 key、6 spec 118 用例、独立形态最小客户端适配层与本地 RPC 均不在本仓库（本分支无 `.ts/.tsx/.js/package.json`） | **外部依赖**；本分支实际交付为 Rust 侧契约/管理面（§7.4 型后端前置面），**不等于完整 T-I20 §7.2 UI 宿主接线**；版本化 DTO/RPC 字段与协商已在 Rust 契约层补齐（§4.1）；TS/React 与独立形态客户端仍需 manager/用户另派或裁定（见 §8） |
| GAP-I20-08 | 真实 DSH 宿主、Windows、Node ≥24.9 环境未测 | 属 T-I19/T-I21/用户实测范围；本报告不作“可用”结论 |
| DEC-03 | 失败信封口径确认项 | 按 T-B03 O-B03-01 两层结构实现（外层 `RemoteResult` + 负载层 `PanelRefusal`），已澄清非缺陷；如用户/契约所有者另有单层统一要求再按独立任务调整（§4.2） |
| DEF-T-I20-01 | 独立验证发现 `dao-ui-host` 声明未使用的 `dao-ipc-protocol` 依赖，`cargo check` 1 warning | **已修复**：删除该依赖，同步 `Cargo.lock`（仅移除该边）与内部依赖边统计（17→16，`dao-ui-host` 4→3 条）；`cargo check --workspace --all-targets --locked` 0 warning |
| OBS-T-I20-01 | 报告套件计数口径不一致（§1 写 4、§7.2 写 5） | **已统一**：+5 suites / +49 tests（`constants_and_envelopes` 7、`methods` 36、`wire_types` 6；lib/doc 0 测试套件） |

---

## 7. 测试与门禁证据（实现者自检，非独立验证）

### 7.1 环境说明

本沙箱未安装 `rust-toolchain.toml` 要求的 `1.100.1`（rustup 远端 404），且无系统 `cc`；自检使用已安装 `rustc 1.96.0`（`RUSTUP_TOOLCHAIN=stable`）+ `--ignore-rust-version`，以本地 `zig cc` 包装作为链接器/`CC`。**CI 与目标环境仍须在 1.100.1 下重跑**；`rust-toolchain.toml` 与各 crate `rust-version = "1.100.1"` 未改。

### 7.2 全量测试

命令（含上述环境变量）：

```bash
# 实现沙箱本地临时包装器（非仓库路径，仅本地自检占位）：
# <zig-cc-wrapper> = 调用本地 zig cc 的临时可执行包装器
# <zig-ar-wrapper> = 调用本地 zig ar 的临时可执行包装器
RUSTUP_TOOLCHAIN=stable CC=<zig-cc-wrapper> AR=<zig-ar-wrapper> \
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=<zig-cc-wrapper> \
cargo test --workspace --locked --ignore-rust-version
```

结果：`RC=0`；**79 suites / 568 passed / 0 failed / 1 ignored**。
- 基线：74 suites / 519 passed / 0 failed / 1 ignored（既有 crate 全数保持）。
- 新增单列：**5 个新测试套件 / 49 个新测试**（`dao-ui-host` lib 单元 0、doc-tests 0、`tests/constants_and_envelopes.rs` 7、`tests/methods.rs` 36、`tests/wire_types.rs` 6；suite 增量 +5 含 0 测试的 lib/doc 套件）。

`cargo check --workspace --all-targets --locked --ignore-rust-version` 输出 0 条 `warning`（`DEF-T-I20-01` 已消除）。

### 7.3 三项门禁

| 门禁 | 命令 | 结果摘要 |
|---|---|---|
| 依赖预算 | `RUSTUP_TOOLCHAIN=stable python3 scripts/check-deps.py` | `RESULT=PASS`；`workspace_members=9`，内部边 16（`dao-ui-host` 3 条：dao-config/dao-core/dao-memory）；tier1 直接外部依赖 3/10、外部总计 16/60；tier2 60/60；tier3 16/60 且与 tier1 MATCH |
| 禁用词/根属性 | `bash scripts/check-unsafe.sh` | `RESULT=PASS`；`crates_checked=9`，`forbid_unsafe_code=OK (9/9)`，`unsafe_token_occurrences=0` |
| SPDX 头 | `python3 scripts/check-spdx-headers.py` | `RESULT=PASS`；`scanned_files=201`，`spdx_header_files=OK (201/201)` |

---

## 8. TS/React 外部依赖与范围边界说明（GAP-T-I20-01）

- 本仓库只包含 Rust workspace；本分支实际交付为 **Rust 侧 UI 契约与管理面（§7.4 型后端前置面）** 【外部历史】：`dao-ui-host` crate（30 方法、47 wire 类型、版本化 DTO/RPC 字段与协商、双层信封、固定串/配置/错误码常量、可注入宿主装配）。
- **仍为外部依赖、未在本分支交付**：
  1. DSH 仓库 `client-ui-dao-memory` 的 `daoMemoryPanel` Host Remote 30 方法桥接（`src/index.ts`）与 `src/types.ts` TS 类型层；【外部历史】
  2. React UI 壳、五标签交互、设置页、`ui-primitives`、locale 字典（panel 162 key / 8 语言，settings 156 key / zh+en 2 语言）与 6 个 spec（118 用例）；【外部历史】
  3. 独立形态最小客户端适配层与本地 RPC（T-C02 §12 全部解耦点）。
- 本仓库无 `.ts/.tsx/.js/.jsx/package.json`；未新增任何运行时 npm 依赖；未修改既有 22 方法 sidecar 协议与 MCP 契约。
- 后续联调需由 T-I19/T-I20 的 TS 侧消费本 Rust 契约层（`invoke` / `invoke_rpc` / `invoke_remote` 或等价传输）；Rust 侧不写业务规则到 UI。**完整 T-I20（§7.2 UI 宿主接线）在 TS/React 与独立客户端交付前不应标注完成**，需 manager/用户裁定是否将本分支定界为后端契约/管理面前置任务并另派 TS/React 任务。

---

## 9. 遗留与下一步

1. 由独立验证（T-V20）与治理复核（T-I20G）复验本分支；实现者不认证自身实现。 【外部历史】
2. 请 manager/用户确认 **DEC-09**（`contentHash` 跨语言规范化）与 **GAP-T-I20-01**（TS/React/独立形态客户端范围边界，是否另派任务）；**DEC-03** 已按 T-B03 O-B03-01 澄清，不再作为阻塞项，如另有统一裁定按独立任务处理。
3. T-I19 装配侧注入 `UiHostParts`（resolved embedding、向量/别名索引、遥测、P2 配置、backfill completion、clock）；T-I21 联调按双形态调用 30 方法（可经 `invoke_rpc` 携带 `protocolVersion`/`apiVersion`）并核对落盘固定串。
4. 在 `rustc 1.100.1` 与达标 Node/Windows 环境重跑 `cargo check/test --workspace --locked` 与真实宿主联调。

---

---

## 10. T-I20G 治理发现处置（基于 `1775dd1` 的 11 项）

| 编号 | 处置 | 证据 |
|---|---|---|
| T-I20G-01 | 已更新 `README.md`、`docs/rust-rewrite/workspace-skeleton.md`、`SECURITY.md`：9 成员 / 69 包 / 16 条内部边，列入 `dao-ui-host`；`6be4456` 的 8 成员/68 包数字标注为历史快照 【外部历史】 | 文档 grep；`check-deps.py` 9 成员/16 边 |
| T-I20G-02 | 报告旧术语已全部改为“历史非官方 TS 包快照” | 报告 grep |
| T-I20G-03 | 报告命令中的本地临时包装器绝对路径已改为 `<zig-cc-wrapper>`/`<zig-ar-wrapper>` 占位并注明非仓库路径 | 报告 §7.1 |
| T-I20G-04 | 外部历史/外部验证引用已补 `【外部历史】` 标注（GAP-I20-04/05、§8、§9 等） | 报告 grep `【外部历史】` |
| T-I20G-05 | 测试套件口径统一为 +5 suites / +49 tests；治理任务号改为 T-I20G；移除过时交付状态表述 | 报告 §1/§7.2/§9 |
| T-I20G-06 | `UiPanelConfig` 默认值与正整数校验改为复用 `dao_config::plugins::CLIENT_UI_DAO_MEMORY_FIELDS` + `validate_object`；未知键严格拒绝；测试覆盖未知键与 schema 默认值一致性 | `src/config.rs`、`config_defaults_and_validation_messages` |
| T-I20G-07 | 删除未使用公开导出/方法（`CRATE_NAME`、`UiError::disabled/code/violations`、`UiHost::new/config/scope/telemetry_mut`、`method_specs`、`into_refusal`）；`violations` 不再进入 wire，报告口径修正 | 符号 grep 0 命中；`cargo check` 0 warning |
| T-I20G-08 | `confirm` 复用 `confirm_in_scope`；删除 `rename_tag` 重复 `require_scope` 与 `test_embedding` 冗余特判；`host.rs` 三段根遍历合并为 `roots_matching`；删除 `UI_METHOD_NAMES`/`UI_NO_SCOPE_METHODS` 重复注册（由 `UI_METHODS` 派生）；新增 `wire_type_names_bind_to_declared_types` 绑定 47 类型 | 代码与 `tests/wire_types.rs` |
| T-I20G-09 | `constants.rs` 注释键名修正为 `maxCandidates`；DEC-03 按 T-B03 O-B03-01 两层结构澄清（非阻塞项） | `src/constants.rs`、报告 §4.2/§6 |
| T-I20G-10 | 已删除未使用 `dao-ipc-protocol` 依赖；`Cargo.lock`、内部边 17→16、报告同步；`cargo check` 0 warning | `Cargo.toml`/`Cargo.lock`/`check-deps.py` |
| T-I20G-11 | 已补版本化 DTO/RPC 字段与协商（`protocolVersion`/`apiVersion`/`negotiate`/`initialize_ui_rpc` + 匹配/不匹配/缺失测试）；TS Host Remote、React UI/五标签/设置页/locale、6 spec、独立形态客户端与本地 RPC 仍为外部依赖并在 §8 明确披露 | `src/version.rs`、`tests/constants_and_envelopes.rs`、`tests/methods.rs` |
| T-I20G-12 | 报告 OBS-T-I20-01 行残留旧测试计数已修正为 `+49 tests / wire_types 6` | 报告 grep |
| T-I20G-13 | 删除公开未使用的 `UiRpcRequest::new`，保留 `from_json`/`negotiate`/`to_json` 实际调用面 | 符号 grep 0 命中 |
| T-I20G-14 | 删除 `config_defaults_and_validation_messages` 中同一非法输入的重复断言 | `tests/constants_and_envelopes.rs` |

[Context: 使用率约 78%；状态摘要：T-I20G 9 项非阻塞处置、10/11 复核与 12-14 复扫清理完成；新增 dao-ui-host 30 方法/47 类型/49 测试；全量 79 suites/568 passed/0 failed/1 ignored，cargo check 0 warning，三项门禁 PASS；bundle/MANIFEST/SHA256SUMS 随本次修复重导。]
