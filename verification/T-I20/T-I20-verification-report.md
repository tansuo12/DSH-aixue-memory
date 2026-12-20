# T-I20 UI 宿主契约分支独立验证报告（1775dd1）

- 任务：T-I20 UI 宿主契约分支（PR 对应分支）独立验证
- 验证角色：DSH-DAO测试
- 日期：2026-12-20（Asia/Shanghai）
- 输入：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I20/T-I20-ui-host.bundle`
  - SHA-256：`3456f60f16ce9233142d03842e60b5463eb2d7be7e38e04142460a33e37c36df`（与派单一致）
  - 分支：`trae/agent-i20-ui-host`，tip `1775dd1f6b96d64b50c1500640fffaf58302c4db`
  - bundle 要求前置基线：`cc336336d8bcb0636edce60260898868243b2b6e`（`main`）
  - 实现报告：分支内 `docs/deliveries/T-I20/T-I20-impl-report.md`（SHA-256 `519176d3429405b12ccd0d37dfa32ad1d0caba58eee7d114b3714de3b6dc6ef9`）
- 对照输入：T-C02 `docs/deliveries/T-C02/ui-contract-baseline.md`；T-I19 目录 `T-I19-T-I20-gap-analysis.md` §3/§5/§7.2/§7.4
- 验证方式：先校验 bundle SHA-256；因 T-I20 bundle 为薄包，需前置 `cc33633`，先在同一干净仓库从相邻 T-I19 bundle 取入同 SHA 的 `main`，再 fetch T-I20 分支并检出；固定 `rustc/cargo 1.100.1` 独立执行全部命令。未推送、未合并、未修改 main/分支。

## 1. 最终结论

**最终判定：FAIL。**

原因（两项，不掩盖）：

1. **验收项 1 明确要求 `cargo check` 0 warning，实际产生 1 条 Cargo manifest 警告**：`crates/adapters/dao-ui-host/Cargo.toml:16` 的 `dao-ipc-protocol` 依赖未被使用（`warning: unused dependency 'dao-ipc-protocol'`），`cargo check --workspace --locked` 与 `cargo test --workspace --locked` 均输出该警告。**DEF-T-I20-01（阻塞验收项 1）**。
2. **T-I20 全范围存在半成品/范围缺口**：本分支仅交付 Rust 侧 `dao-ui-host` 契约与管理面（30 方法/47 类型等），未实现 T-C02 C2 / gap analysis §3.3.2 要求的**版本化 DTO/RPC 字段与协商**，也无 T-I20 §7.2 的 TS Host Remote、React UI、locale 162/156、6 spec 118 用例、独立形态最小客户端适配层/本地 RPC；无任何 TS/JS/npm 文件。**GAP-T-I20-01（范围缺口，需 manager/用户裁定，不等同于代码缺陷）**。实现报告 §8 仅披露 TS/React 外部依赖，未披露版本化 RPC/传输适配缺失。

**已通过部分**：`cargo test --workspace --locked` 独立复跑 **79 suites / 565 passed / 0 failed / 1 ignored**；`check-deps.py`（9 成员 / 内部边 17 / tier1 3 直接、16 总计、tier2 60、tier3 16 MATCH）、`check-unsafe.sh`（9/9，0 token）、`check-spdx-headers.py`（200/200）均 `RESULT=PASS`；30 方法/47 wire 类型/5 中文串/4 配置键与 10 上限/4 本地码/双层信封/分页过滤/批量/Embedding 分支等契约核对通过；`SIDECAR_METHODS` 仍 22；无既有 crate src 改动、无新增外部/npm 依赖、无 unsafe、无 merge、未合并 main。

## 2. 验证项结果总览

| # | 验收项 | 结果 | 说明 |
|---|---|---|---|
| 1 | bundle verify + 干净 clone 取 1775dd1；固定 1.100.1 `cargo test` 79/565/0/1；`cargo check` **0 warning**；check-deps 9 成员、unsafe 9/9、SPDX 200/200 | **部分 FAIL** | 测试/门禁/成员数/unsafe/SPDX PASS；**cargo check 产生 1 条 unused dependency 警告 → 0 warning 不满足** |
| 2 | 对照 T-C02 与 gap analysis 核对 30 方法、47 类型、双层信封、5 中文串、配置/上限、4 本地码、批量/分页/Embedding 测试 | **PASS**（附非阻塞观察） | 见 §4；方法/类型顺序与数量精确匹配；字段级、串、配置、错误码、测试核对通过；非阻塞 OBS 见 §6 |
| 3 | 边界：未改 SIDECAR_METHODS（22）与既有 crate src；无新增外部/npm 依赖；无 unsafe；SPDX 齐全；无 merge、未合并 main；workspace 8→9 | **PASS** | 17 文件全为新增 crate + 根 Cargo.toml/Cargo.lock + 报告；`dao-ipc-protocol/src/lib.rs` diff=0；既有 crates src 0 改动；无 package/TS；9 成员 |
| 4 | 核对报告声称 vs 事实；DEC-03 双信封、DEC-09 contentHash 固定字段序 + golden hash；GAP-I20-01/02 类型化降级；越界/半成品单列 | **PASS（核对）/ 发现差距** | DEC-03/DEC-09/GAP-I20-01/02 基本如实；发现测试套件计数表述不一致、未披露 cargo 警告、版本化 RPC/TS 壳半成品缺口单列 |
| 5 | 只读、不推送不合并；输出报告/共享副本/evidence | **PASS** | 见 §8 |

## 3. 输入校验、测试与门禁

### 3.1 输入包与干净检出

```text
$ sha256sum .../T-I20/T-I20-ui-host.bundle
3456f60f16ce9233142d03842e60b5463eb2d7be7e38e04142460a33e37c36df（一致）

$ git bundle list-heads T-I20-ui-host.bundle
1775dd1f6b96d64b50c1500640fffaf58302c4db refs/heads/trae/agent-i20-ui-host

# 空仓库直接 verify（记录薄包前置要求）
error: Repository lacks these prerequisite commits:
error: cc336336d8bcb0636edce60260898868243b2b6e
empty_verify_exit=1

# 用同 SHA 的相邻 T-I19 bundle main cc33633 补入前置后：
$ git rev-parse main / HEAD
cc336336d8bcb0636edce60260898868243b2b6e
1775dd1f6b96d64b50c1500640fffaf58302c4db
$ git bundle verify T-I20-ui-host.bundle
... is okay
The bundle contains this ref: 1775dd1... refs/heads/trae/agent-i20-ui-host
The bundle requires this ref: cc336336d8bcb0636edce60260898868243b2b6e
verify_with_base_exit=0
```

- 输入包 SHA-256 与派单一致；分支 tip 为 `1775dd1`，`main` 为 `cc33633`。
- **OBS-T-I20-04（输入封装）**：T-I20 bundle 是薄包（不内嵌 `main cc33633`），单独无法 `git bundle verify`/clone；本验证用相邻同 SHA 的 T-I19 bundle `main` 补入前置后完成 verify 与 clean 检出。非分支缺陷。
- 本环境工具链：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`，仓库 `rust-toolchain.toml` 生效，未加 `--ignore-rust-version`。

### 3.2 独立执行结果

```text
$ cargo test --workspace --locked
suites=79 passed=565 failed=0 ignored=1
TEST_EXIT=0
```

新增 crate 测试明细（与报告 §7.2 一致）：

```text
dao-ui-host lib unittests: 0 passed
tests/constants_and_envelopes.rs: 6 passed
tests/methods.rs: 35 passed
tests/wire_types.rs: 5 passed
Doc-tests dao_ui_host: 0 passed
合计 46 个新测试；74+5 suites，519+46 passed
```

```text
$ python3 scripts/check-deps.py
workspace_members=9
workspace_manifest_check=OK (edition=2024, rust-version=1.100.1, 9/9)
workspace_internal_runtime_edges=17（含 dao-ui-host 4 条：dao-config/dao-core/dao-ipc-protocol/dao-memory）
tier1_direct_runtime_dependencies=3 (limit=10) PASS
tier1_external_total=16 (limit=60) PASS
tier2_external_total=60 (limit=60) PASS
tier3_external_total=16 (limit=60) PASS；tier3_crosscheck_vs_tier1=MATCH PASS
forbidden_dependencies=none PASS；dependency_rust_version_compat=OK PASS
RESULT=PASS（DEPS_EXIT=0）

$ bash scripts/check-unsafe.sh
crates_checked=9
forbid_unsafe_code=OK (9/9 crate roots)
unsafe_token_occurrences=0
RESULT=PASS（UNSAFE_EXIT=0）

$ python3 scripts/check-spdx-headers.py
scanned_files=200
spdx_header_files=OK (200/200)
RESULT=PASS（SPDX_EXIT=0）
```

### 3.3 阻塞缺陷：`cargo check` 非 0 warning（DEF-T-I20-01）

独立复跑（固定 1.100.1，冷/缓存均复现）：

```text
$ cargo check --workspace --locked
warning: unused dependency `dao-ipc-protocol`
  --> crates/adapters/dao-ui-host/Cargo.toml:16:1
   |
16 | dao-ipc-protocol = { workspace = true }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `warn` by default
help: consider removing the dependency on `dao-ipc-protocol`
warning: `dao-ui-host` (manifest) generated 1 warning
EXIT=0
```

- `cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked` 同样输出该警告；`grep -R dao_ipc_protocol crates/adapters/dao-ui-host` 无任何使用。
- 直接违反本轮验收项 1“`cargo check` 0 warning”。修复方向（由实现者执行）：移除 `dao-ui-host/Cargo.toml` 中 `dao-ipc-protocol` 依赖，并同步 `Cargo.lock` 与 `check-deps` 内部边统计（17→16，报告 4 条内部边→3 条）；或不移除则需给出真实使用理由并消除警告，但当前未使用。
- 证据：`evidence/03-warning-repro.txt`、`evidence/local-check-test-gates.log`、`evidence/01-tests-and-gates-summary.txt`。

## 4. T-C02 / gap analysis 契约逐项核对

### 4.1 30 个 Remote 方法（`src/constants.rs` + `src/dispatch.rs` + `src/methods.rs`）

独立脚本对照 T-C02 §4 30 行与 `UI_METHODS`：

```text
T-C02 methods rows: 30
Rust UI_METHODS entries: 30
names_equal_order= True
arity/optional mismatches: 0
no_scope methods: ['runtimeInfo','rebuildVectorIndex','testEmbedding','wakeTelemetry'] count 4
scope_required=26
```

- 方法名、顺序、显式位置参数个数、可选尾参数（`memories` 4/4、`testEmbedding` 1/1、`backfillAliases` 2/1、`confirmForgetting` 2/1）全部一致；`explicit_trailing_parameters_and_envelopes` 测试断言缺尾参返回 `MEMORY_INPUT_INVALID`。
- scope 规则：4 免 / 26 需；`all_30_methods_scope_matrix` 逐方法在未绑定 scope 下断言需 scope 者 `{"ok":false,"code":"MEMORY_SCOPE_UNBOUND"}`，免 scope 者不返回该码。
- 批量：`confirmMany`/`rejectMany` 101 个 id 拒绝；`deleteMany` 上限 `maxMemories`（测试配置 3，4 个拒绝）；逐项失败不中止；`readIds` trim 判空、保留原始 id、单 id ≤256，测试覆盖。
- 分页/过滤/`hasMore`：`memories_pagination_filter_and_has_more_frozen_semantics` 覆盖先分页后过滤、`total` 过滤后、`hasMore` 过滤前页满（含 `total=1 < pageSize=2` 且 `hasMore=true`）、tag 精确匹配、query 过滤、offset、limit=0/1.5 回落 `maxMemories`；符合 T-C02 §6 冻结现状。
- 参数顺序/consent：`parameter_order_and_consent_strict_true` 覆盖 `aliases` 句柄顺序与 `confirmForgetting` 仅布尔 `true` 透传（字符串 `"true"` 被拒）；`confirmForgetting` 需 scope、consent=false 返回 `MEMORY_CONSENT_REQUIRED`。
- 写入/编辑/删除：`create` 固定 `authority=authoritative`、`sourceRefs=["ui:dao-memory-manager"]`、`producer=dao-memory-ui`、`producerVersion="1"`、`observedAt`/`recordedAt` 用宿主时钟、`contentHash` 规范化 hash、随机 UUID；`update` 保留非受管字段、`observedAt` 沿用、`recordedAt` 更新、值未变沿用旧 `contentHash`、非 active 返回 `MEMORY_CONFLICT`；`deleteMemory`/`deleteMany` 落盘固定中文 reason。
- 标签改写：`renameTag` 当 `from===to` 返回 `{updated:0,failed:[]}`；active 与 candidate 均生成 supersede revision，candidate 保持 `Candidate` 不确认；`deleteTag` 删除标签；`changeReason` 用 `标签管理：{from/tag}` 截断 256 UTF-16；测试覆盖。
- 遗忘/P2：遗忘列表、consent gate、dismiss 不存在 `MEMORY_NOT_FOUND`、P2 启用/禁用矩阵与未绑定 scope 优先级（`MEMORY_SCOPE_UNBOUND` 优先）测试通过；P2 边界校验复用既有 `P2Gate`（512/32/256、128/1024）。
- `testEmbedding` 特殊分支：无 service/null 草稿 `{"ok":false,"code":"EMBEDDING_DISABLED"}`（无 message）；非法草稿 `EMBEDDING_CONFIG_INVALID` + message（不回显内联密钥）；探针成功 `{ok:true,dimensions,model,models}`；模型列表失败保留成功且 `models:[]`；探测网络失败 `EMBEDDING_REQUEST_FAILED` + message；5 个测试覆盖。
- 30 方法具体语义（list/tags/reviewAlert/aliases/retireAlias/backfill/wakeTelemetry/runtimeInfo/rebuildVectorIndex/forgetting/P2/create/update/tag 改写等）均落到 `UiHost` 强类型方法 + `dispatch` 分发；测试 `methods.rs` 35 用例覆盖。

### 4.2 47 个 wire 类型（`src/wire.rs` + `tests/wire_types.rs`）

```text
T-C02 wire rows = 47；Rust WIRE_TYPE_NAMES = 47；order_equal=True；unique=47
22 interface（struct）+ 25 type（判别联合/结果联合/字面量枚举）
```

- 逐类型核对 `§3.2` 字段级清单：22 个 interface 的 Rust 字段与 T-C02 一一对应（`WakeTelemetryView` 3、`CandidateView` 14、`MemoryView` 14、`MemoryDraft` 6、`PanelRefusal` 1、`RuntimeEmbedding` 5、`MemoryPage` 3、`MemoryMutation` 3、`BatchItemResult` 3、`TagCount` 2、`TagMutationOutcome` 2、`AliasView` 8、`ReviewAlert` 3、`ForgettingProposalView` 10、`ForgettingConfirmationValue` 5（2 可选）、`P2StatusView` 10、`DreamProposalView` 5、`ExperienceFeedbackView` 4、`P2MaintenanceOutcomeView` 3（failed 项为 `{kind,error}`）、`EmbeddingTestDraft` 16 全可选、`P2DreamDraft` 2、`P2FeedbackDraft` 3）。
- 25 个 type：`MemoryValue` 5 分支（text/number+unit/boolean/enum/ref）、`ExperienceFeedbackKindView` 5 字面量、`EmbeddingTestResult` 特殊失败分支、`ConfirmResult`/`ForgettingDismissResult` `{ok:true}`、其余结果联合 `{ok:true,value:...}` / `PanelRefusal`；`MemoryPage.hasMore` 可选字段存在时输出、缺省省略；可选 `code`/`revisionId`/`purged` 缺省省略。
- 测试 `wire_types.rs` 5 用例：47 名称唯一/22 interface 存在、五分支与边界 + golden contentHash、各 draft 解析、全部视图/结果 JSON 形状、全部结果联合成功/拒绝形状。
- 证据：`evidence/02-contract-crosscheck.txt`、`wire_types.rs` 执行日志。

### 4.3 固定中文串、配置、上限、错误码

- **5 条固定中文串**（逐字节断言，`tests/constants_and_envelopes.rs::fixed_chinese_strings_are_byte_exact`）：
  - `用户在 DAO 记忆面板驳回候选`
  - `用户在 DAO 记忆面板批量驳回候选`
  - `用户在 DAO 记忆管理中删除记忆`
  - `用户在 DAO 记忆管理中批量删除记忆`
  - `标签管理：`（全角冒号 U+FF1A，字节 `EF BC 9A`），模板 `标签管理：{source}` 截断 256 UTF-16 码元（300 字符测试截到 256）。
- **4 个配置键**：`maxCandidates=20`、`maxMemories=500`、`maxBackfillFacets=20`、`reviewAlertThreshold=5`；`UiPanelConfig::new`/`from_json` 校验正安全整数（1..=9_007_199_254_740_991），错误串逐字 `dao-memory-panel: <key> must be a positive integer`；消费点：`list`/`reviewAlert` 用 `maxCandidates`，`memories`/`deleteMany` 用 `maxMemories`，`backfillAliases` 用 `maxBackfillFacets`，`reviewAlert` 用 `reviewAlertThreshold`。
- **10 个上限常量**：`TAG_LIMIT=8`、`TAG_MAX_CHARS=32`、`BATCH_LIMIT=100`、`QUERY_MAX_CHARS=200`、`DEFAULT_MAX_MEMORIES=500`、`DREAM_SUMMARY_MAX_CHARS=512`、`DREAM_SOURCES_MAX=32`、`DREAM_SOURCE_MAX_CHARS=256`、`FEEDBACK_SUBJECT_MAX_CHARS=128`、`FEEDBACK_BODY_MAX_CHARS=1024`；`limits_match_contract_constants` 逐项断言。
- **4 个本地错误码**：`MEMORY_SCOPE_UNBOUND`、`MEMORY_PANEL_UNAVAILABLE`、`MEMORY_TELEMETRY_DISABLED`、`MEMORY_VECTOR_INDEX_UNAVAILABLE`；`UiErrorCode` 复用既有 `MemoryErrorCode`/`EmbeddingErrorCode`，其余既有词汇用 `Raw(&'static str)` 透传，未新增稳定码。

### 4.4 双层信封与 DEC-03

- 负载层 `UiHost::invoke` 返回方法负载：成功按 T-C02 各类型 `{ok:true,...}` 形状；拒绝 `PanelRefusal {ok:false,code}`。
- 外层 `UiHost::invoke_remote`：已投递方法返回 `{ok:true,value:<payload>}`（负载内可为拒绝）；未知方法/参数个数错误返回 `{ok:false,error:{code}}`。
- 测试同时断言两种失败形状（`envelope_layers_support_both_failure_shapes`、`explicit_trailing_parameters_and_envelopes`）；T-C02 自身 `:91/§2/§4` 与 `:468/§12` 的冲突在实现报告 §4/§6 如实写明“DEC-03 待裁定、不自行裁定”，**处理如实**。
- 但 T-C02 C2 / gap analysis §3.3.2 的**版本化 RPC 字段/协商**在本分支完全缺失（见 §5）。

### 4.5 DEC-09 contentHash 与 GAP-I20-01/02

- **DEC-09**：`MemoryValue::canonical_json` 按固定字段序（`{"type":"text","text":...}`、number `type,number,unit`、boolean、enum、ref）生成 `JSON.stringify(value)` 等价文本，`content_hash` = SHA-256；测试硬编码 golden hash。独立用 Python `hashlib.sha256` 计算 `{"type":"text","text":"red"}` → `260395a7...`、`{"type":"number","number":3,"unit":"kg"}` → `4e493bcc...`，与测试/实现一致。报告如实注明 DEC-09 仍待裁定、跨语言 golden 需参照包复核；**处理如实**。残余风险：`js_number_text` 仅近似 JS Number 序列化（极端指数/精度场景未覆盖，非当前焦点）。
- **GAP-I20-01**：`backfillAliases` 未注入 `backfill_completion` 时返回 `UiErrorCode::Raw("MEMORY_RUNTIME_UNAVAILABLE")`（既有契约词汇，不新增稳定码），测试断言 `{"ok":false,"code":"MEMORY_RUNTIME_UNAVAILABLE"}`；注入 completion 后可执行并遵守 `maxBackfillFacets=1` 上限（只检查 1 个 facet）。**类型化降级已实现**（以 `Raw` 承载既有词汇；非专用枚举变体，符合 gap analysis §3.6 不新增码口径）。
- **GAP-I20-02**：`UiHostParts` 可注入扩展句柄；缺省时 `runtimeInfo` 返回 `enabled:false` disabled 路由、`rebuildVectorIndex` 返回 `MEMORY_VECTOR_INDEX_UNAVAILABLE`、`wakeTelemetry` 返回 `MEMORY_TELEMETRY_DISABLED`、`testEmbedding(null)` 返回 `EMBEDDING_DISABLED`、P2 缺省返回 `MEMORY_DISABLED`；均有测试/代码核对。**类型化降级已实现**；T-I19/T-I21 装配注入仍待后续任务。

## 5. 范围缺口/半成品（GAP-T-I20-01）

按 gap analysis §5.1/§7.2：T-I20 原始范围包含（1）版本化、传输无关的 DTO/RPC（`T-C02 C2` / §3.3.2）、（2）DSH 仓库 `client-ui-dao-memory` 的 `daoMemoryPanel` Host Remote 30 方法、（3）React UI/五标签/设置页/locale 162+156/6 spec 118 用例、（4）独立形态最小客户端适配层与本地 RPC；§7.4 另列“若 DEC-01/02 选 A 的后端前置任务包”作为 Rust 管理面/RPC 投影。

本分支实际事实：

 - 仅新增 Rust crate `crates/adapters/dao-ui-host`（17 文件，+6379）：30 方法同步 Rust 管理面 + 47 类型 + 双层信封 + 常量/配置/错误码/测试；其形态与 §7.4 的“Rust 管理面”接近，不等于 §7.2 的 T-I20 UI 宿主接线。
- `grep -RInE 'protocolVersion|protocol_version|apiVersion|negotiate|initialize' crates/adapters/dao-ui-host/src crates/adapters/dao-ui-host/tests` → **0 命中**；无版本字段、无版本协商、无传输协议。
- `git ls-files` 中无 `.ts/.tsx/.js/.jsx/package.json`；无 Host Remote、React 组件、locale、6 spec、独立形态客户端/local RPC。
- 实现报告 §8/GAP-I20-07 如实写“TS/React UI 壳...不在本仓库”，但未明确登记“版本化 DTO/RPC 字段与协商缺失”和“独立形态本地 RPC/客户端缺失”；亦未说明本分支实际是后端管理面（§7.4 型）而非完整 T-I20（§7.2）。
- 结论：**构成 T-I20 任务范围缺口/半成品**；不把它重复计为 Rust 代码缺陷，但也不能以“T-I20 完成”验收。需 manager/用户明确：是否将本分支重新定界为“T-I20 后端契约/管理面前置任务”（如按 §7.4），并另派 DSH TS/React 与版本化 RPC/独立客户端任务；在此之前整体 T-I20 不应标注完成。

## 6. 报告声称 vs 事实（其他）

- **OBS-T-I20-01（报告表述不一致）**：报告 §1 写“新增 46 个测试（**4 个**新测试套件 + 0 测试的 lib/doc 套件）”，§7.2 写“**5 个**新测试套件 / 46 个新测试”；实际 `tests/` 为 3 个集成测试文件（6+35+5=46 用例），`lib` 0、`doc-tests` 0，`cargo test` suite 总数 74→79（+5，含 0 测试 lib/doc 套件）。46 用例与 79 suites 事实正确，但“4 个新测试套件”表述与实测 suite 增量不一致。
- **OBS-T-I20-02（非阻塞）**：`tags()` 同数排序使用 Rust 字典序 `left.tag.cmp`，非 JS `localeCompare`；报告 GAP-I20-03 已披露，测试仅覆盖 ASCII 同数排序，非 ASCII 排序未验证。
- **OBS-T-I20-03（非阻塞，测试覆盖）**：10 个上限常量均有常量测试；tag 上限（8/32）、批量上限 100、deleteMany `maxMemories`、分页/过滤/`hasMore`、EmbeddingTestResult 分支均有行为测试；但 `QUERY_MAX_CHARS=200` 的截断行为、`DREAM_*`/`FEEDBACK_*` 数值边界（512/32/256/128/1024）未在 `dao-ui-host` 测试中直接打边界用例（代码复核确认由既有 `P2Gate` 校验；建议补边界测试以防漂移）。
- **DEC-03/DEC-09**：实现报告如实标明待裁定，未伪装已裁定；代码按 T-B03 分层同时支持两种失败形状，golden hash 正确；**如实**。
- **GAP-I20-01/02**：实现报告称“类型化降级”，实测已实现（`Raw("MEMORY_RUNTIME_UNAVAILABLE")` + 缺省句柄错误/disabled 路由），与既有词汇口径不冲突；**基本如实**（建议将“类型化”表述细化为“既有词汇 Raw 码 + UiError”，避免误认为新增枚举变体）。
- **未披露项**：报告未提及 `cargo check` 的 unused dependency 警告；§7.2 仅报告测试与门禁结果，未把“0 warning”列为自检结果，实际存在 1 条 manifest warning。

## 7. 缺陷/观察编号与复现

- **DEF-T-I20-01（阻塞验收项 1）**：`cargo check --workspace --locked` 产生 1 条警告：`crates/adapters/dao-ui-host/Cargo.toml:16` 未使用依赖 `dao-ipc-protocol`。
  - 复现：`cd /tmp/ti20-repo && cargo check --workspace --locked`（固定 1.100.1）→ 输出 `warning: unused dependency 'dao-ipc-protocol'` / `warning: 'dao-ui-host' (manifest) generated 1 warning`，exit 0。
  - 证据：`evidence/03-warning-repro.txt`、`evidence/local-check-test-gates.log:25-33,46-54`。
  - 修复建议（实现者执行）：删除该未使用依赖，更新 `Cargo.lock` 与 `check-deps` 内部边（17→16）及报告；随后重跑 `cargo check/test` 与三门禁。
- **GAP-T-I20-01（范围缺口/半成品，非代码缺陷，需 manager 决策）**：版本化 DTO/RPC 字段/协商、TS Host Remote、React UI、locale、6 spec、独立形态客户端/本地 RPC 均未交付；见 §5。
- **OBS-T-I20-01**：测试套件计数表述“4 个新测试套件”与实测 +5 suites 不一致（46 用例正确）。
- **OBS-T-I20-02**：`tags()` 非 ASCII 同数排序未按 `localeCompare` 实现/验证（报告已列 GAP-I20-03）。
- **OBS-T-I20-03**：若干数值上限边界/query 截断行为缺少直接边界测试（建议补）。
- **OBS-T-I20-04**：T-I20 bundle 为薄包，依赖 `cc33633` 前置；单独无法 verify/clone，本验证借用相邻 T-I19 bundle 的同 SHA main 后完成 verify/clean 检出。建议导出包内嵌 base 或与 base bundle 一起交付。

## 8. 未覆盖项

1. **版本化 UI RPC/传输协商、Host Remote、独立形态客户端/本地 RPC、React UI、五标签/设置页、locale 162/156、6 spec 118 用例**：未交付、未测试（见 §5）。
2. **真实 DSH 宿主 / Node ≥24.9 / Windows**：未实测；T-C02 契约的 6 spec 依赖参照包/达标 Node 环境。
3. **T-I21 双形态联调**：未进行；`UiHostParts` 的 T-I19 真实装配注入尚未落地。
4. **`cargo-deny`/`cargo-audit`/`check-license-policy.py`、`--all-features`**：未执行（无新增外部依赖/锁文件仅增 workspace 包；报告未声明通过）。
5. **跨语言 `contentHash` 参照 golden**：DEC-09 待裁定；本环境仅独立核对简单 value 的固定字段序/golden hash（Python 与 Rust 一致），尚未与 TS 参照包全量比对数/字符串极端格式。
6. **`tags()` `localeCompare`**：仅 ASCII 测试，未覆盖非 ASCII 排序。

## 9. 交付物与证据索引

- 工作区报告：`verification/T-I20/T-I20-verification-report.md`
- 共享副本：`/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I20/T-I20-verification-report.md`
- 证据目录：`verification/T-I20/evidence/`（同步副本至共享 `T-I20/evidence/`）：
  - `00-input-verify.txt`：bundle SHA-256、list-heads、薄包前置错误与补入 base 后 verify、HEAD/main、报告哈希
  - `local-check-test-gates.log`：固定 1.100.1 完整 cargo check/test/三门原始日志
  - `01-tests-and-gates-summary.txt`：79/565/0/1、新套件计数、门禁/工具链摘要
  - `02-contract-crosscheck.txt`：30 方法/47 类型名称、顺序、arity、scope 与 T-C02 §3.2 字段清单对照
  - `03-warning-repro.txt`：cargo check 警告独立复现原始输出
  - `04-scope-deps-boundary.txt`：diff/stat、changed files、SIDECAR_METHODS 22、Cargo/lock diff、npm/既有 src 核对、unsafe 扫描
  - `05-report-vs-facts.txt`：报告声称 vs 事实、版本化 RPC/TS 缺失、GAP-01/02、DEC-03/09 核对
- 对照输入快照：T-C02 分支内 `docs/deliveries/T-C02/ui-contract-baseline.md`；gap analysis 位于 `/trae/shared/agv2_35be5a52b909d0ee4d917cf504adb00058666077/T-I19/T-I19-T-I20-gap-analysis.md`。

## 10. 合规声明

- 只读验证：未推送、未合并、未修改被验分支、`main` 或输入 bundle；clean repo 与构建均在 `/tmp`。
- 所有结果来自本环境固定 1.100.1 独立执行与原始输出；未引用实现者“已通过”自述；输入包前置问题与代码警告均如实记录；DEC-03/DEC-09 未裁定事实与范围缺口未掩盖。
