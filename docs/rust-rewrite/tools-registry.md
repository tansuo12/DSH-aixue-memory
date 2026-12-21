# T-I24 — 12 个模型工具：注册、Schema、门控与处理器

> 计数口径：本文中的测试、包、头文件或依赖计数为对应阶段快照，非当前 main 计数；当前代码事实、版本、已验证环境与复现命令见仓库根 [PROGRESS.md](../PROGRESS.md)。

| 项 | 值 |
|---|---|
| 任务卡 | T-I24 12 个模型工具（核心 7 + P2 5；责任角色：`dsh-backend`） |
| 执行日期 | 2026-12-20（Asia/Shanghai） |
| 基线链 | T-I10 → T-I11 → T-I22 → T-I12（`f67907e8…`）→ T-I16（修订件）→ T-L03 v4（`8ea044d5…`）→ T-I14（`650d533f…`）→ T-I15（`aa9692e6…`）→ T-I23（`74e18c59…`）；**本行为 T-I24 补丁应用基线（止于 T-I23），当前 8 成员发布链见 `license-provenance.md` 基线起点**，均以 `deliveries/` 当前件为准 【外部历史】 |
| 输入 | T-C01 §3.1、§6.1、§6.4、§7 行 32/61、§8.3；T-I14 工具契约骨架；T-I15 P2 运行时/`P2Gate`；T-I23 向量索引与语义 embedding 接缝；历史非官方 TS 包 `dao-memory` `tool-specs.ts`/`tools.ts`/`tool-handlers.ts`/`p2-tools.ts`/`capability.ts`/`trace.ts` 与其 spec（只读参照） |
| 唯一主交付物 | 可干净应用补丁 `T-I24-tools-registry.patch`（交付副本 `deliveries/T-I24/T-I24-tools-registry.patch`）；本文件为七项工件、行为/差异/验证说明与手工步骤 【外部历史】 |
| 变更范围 | 新增 `crates/core/dao-memory/src/{capability,tool_handlers,tool_registry,trace}.rs`、3 个测试文件 + 1 个测试辅助模块、本说明；修改 `src/error.rs`（仅新增既有基线码 `MEMORY_CAPABILITY_DENIED` 枚举变体与构造器）、`src/lib.rs`（新增模块与导出）。**不改 `Cargo.toml`/`Cargo.lock`/`deny.toml`/既有模块行为**，不新增外部 crate（含 optional）或 feature |
| 结论 | 12 个工具（核心 7 + P2 5）全部有注册项、参数 schema、门控、能力守卫与处理器；P2 默认关闭且禁用态不创建运行时、不触碰 `p2StatePath`，调用返回 `MEMORY_DISABLED`；新增稳定错误码 **0**（仅复用既有 §6.1 `MEMORY_CAPABILITY_DENIED` 等码）；`unsafe` 0；新增 42 个测试，全工作区默认 `404 passed / 0 failed / 1 ignored`（`--all-features` `412 passed / 0 failed / 1 ignored`）；依赖/unsafe/SPDX/许可证/deny/audit 全部通过；Windows 与真实宿主接线未实测（见 §7） |

---

## 0. 七项任务工件

| # | 工件 | 本卡口径 |
|---:|---|---|
| 1 | **目标** | 在 Rust 侧实现 12 个模型工具（`dao_memory_search/get/object/facets/remember/forget/trace` 与 `expand_summary/evidence/evidence_segment/trajectory/related`）的注册、参数 schema、门控、能力守卫、语义处理器与底层联动，保持名称、参数、文本输出、错误码与历史非官方 TS 包快照等价。 |
| 2 | **输入** | T-C01 §3.1/§6.1/§6.4/§7/§8.3；T-I12/T-I14/T-I15/T-I23 当前交付件；历史非官方 TS 包 `dao-memory` 工具相关源码与 spec（只读参照）。 |
| 3 | **依赖** | T-I12、T-I14、T-I15、T-I23（链上含 T-I10/T-I11/T-I22/T-I16/T-L03 v4）。 |
| 4 | **允许操作** | 仅后端实现/测试/补丁；新增工具注册、schema、能力守卫、处理器、trace 渲染与测试；不改已冻结契约接口，不改主仓库根，不建分支/工作树，不合并。 |
| 5 | **验收条件** | ①12 工具名称/核心参数/必填可选/文本输出形态/不可信前缀与 T-C01 §3.1 及 spec 一致；核心 7 受 `toolsEnabled`+scope 约束，P2 5 受 `toolsEnabled`+`p2Enabled`+`p2ExpansionTools` 门控且默认不暴露；②read/write/trace 能力映射与 `capabilityMode: enforced` 拒绝、`remember` 仅候选、`forget` 仅撤回本会话未确认候选、`maxExpansionsPerStage` 默认 3 与 `MEMORY_EXPANSION_LIMIT`、P2 空/不存在/kind 不匹配/未 grounding 错误码等价；③工具与 memory/cold/vector/P2 联动、有界性/错误码/日志脱敏测试通过；④依赖/unsafe 合规；补丁干净可应用+手工步骤；独立验证 T-V24 通过（由 `dsh-test-engineer` 执行）。 |
| 6 | **唯一主交付物** | `deliveries/T-I24/T-I24-tools-registry.patch`（附 `tools-registry.md`、`FILES.tsv`、`SHA256SUMS.txt`、`evidence/`）。 【外部历史】 |
| 7 | **责任角色** | `dsh-backend`（后端实现；验证独立性由 `dsh-test-engineer` 在 T-V24 复核）。 |

---

## 1. 实现范围与模块

| 文件 | 职责 |
|---|---|
| `crates/core/dao-memory/src/capability.rs` | 能力动作映射（12 工具 → `read`/`write`/`trace`）、进程内 `MemoryCapabilityRegistry`（默认/显式授予/回收/释放/列表）、单调守卫 `MemoryToolGuard`（仅带 Session 的 DAO 工具生效；拒绝结构含 §6.4 `reason` 与 `info`） |
| `crates/core/dao-memory/src/tool_handlers.rs` | 7 个核心工具处理器与 5 个 P2 展开处理器；`ToolStore` 接缝及 `Ledger` 适配、冷会话/冷索引/证据/语义/向量/trace 接缝与 `ColdService`/`VectorIndex` 适配；有界文本、句柄/指针/引用解析、可见性与 use 过滤、候选与撤回；全部固定错误文本与错误码 |
| `crates/core/dao-memory/src/tool_registry.rs` | `MemoryToolRegistry`：12 工具注册项、schema、暴露门控、参数校验、能力守卫与调用分发；`ToolDependencies` 依赖注入；`ToolResult`（文本输出 + `render_text_output`） |
| `crates/core/dao-memory/src/trace.rs` | `plugin:dao-memory/trace` 与 `plugin:dao-substrate/frame` 记录筛选（最新在前、1..=20）、固定行渲染与 UTF-8 字节截断；`ToolTraceSource` 宿主接缝 |
| `crates/core/dao-memory/src/error.rs` | 新增 `MemoryErrorCode::CapabilityDenied`（**既有** §6.1 码 `MEMORY_CAPABILITY_DENIED`，非新码）与 `MemoryError::capability_denied`；其余错误码不变 |
| `crates/core/dao-memory/src/lib.rs` | 导出上述模块与公开类型/函数 |
| `crates/core/dao-memory/tests/tool_support/mod.rs` | 测试替身：`TestStore`/`TestTraceSource`/`TestEvidence`/账本与修订构造辅助（不在库导出） |
| `crates/core/dao-memory/tests/tool_capability.rs` | 4 个测试：12 工具动作映射、注册表默认/授予/回收/释放/归一化、守卫拒绝结构与放行条件、`capabilityMode: enforced` 集成 |
| `crates/core/dao-memory/tests/tool_handlers.rs` | 32 个测试：`format_value`、search（热/过滤/use/可见性/冷会话/证据/冷索引/语义重排/真实 `VectorIndex`/会话摘要/跨会话/预算/错误）、get（句柄/历史/详情/截断/episode 证据/Session 指针/展开预算/回调）、object、facets、remember/forget、trace、真实 `ColdService` 联动 |
| `crates/core/dao-memory/tests/tool_registry.rs` | 6 个测试：12 注册项与 T-C01/T-I14 契约逐条对照、门控矩阵与 P2 禁用零副作用、全 12 工具参数校验边界、全 12 工具成功/权限/底层失败、P2 节点错误码与字节上界、账本联动/治理/热路径只读 |

**明确不做（边界）**：不改 T-I14 `tools.rs` 骨架行为（`HANDLER_STATUS` 与 `registration_deferred_to_t24` 为兼容占位保留）；不改 T-I15 `P2Gate`/`P2Runtime` 与 T-I23 向量/embedding 接口；不实现 T-I25 MCP 传输（复用本卡注册表/规格/处理器）；不实现 `buildTrace` 记录写入（仅实现 `dao_memory_trace` 读取与渲染）；不接 Cordis/DSH 宿主；不写密钥/个人数据/日志。

---

## 2. 12 个工具与契约基线逐条对照

| # | 工具名 | 必填参数 | 可选参数 | 能力 | 门控 | 文本输出/语义 |
|---:|---|---|---|---|---|---|
| 1 | `dao_memory_search` | `query` | `subjectId`、`facetPrefix`、`observedAfter`、`observedBefore`、`space`、`limit` | `read` | `toolsEnabled`+scope | `hot <id>.<facet>=<value> [<authority>] valid=..`；冷/向量/会话行；无结果 `no matching memory`；limit 夹到 `1..=topK`；冷禁用/失败/证据不可用固定码 |
| 2 | `dao_memory_get` | `memoryId` | `includeHistory` | `read` | 同上 | `<memory>@<rev> <kind> [<authority>] <subject>.<facet>=<value>...`、`reason=`/`refs=`、`head=`、`evidence=`、历史；每阶段成功展开默认 3，超限 `MEMORY_EXPANSION_LIMIT`；输出按 `maxExpandedBytes` 截断 |
| 3 | `dao_memory_object` | `subjectId` | `facetPrefix`、`space`、`asOf` | `read` | 同上 | `- <subject>.<facet> <kind>=<value> [<facts> <id>@<rev>... conflict]`；仅 `fact` 用途 + 可见性；空 `no active memory for this object`；拒绝 `MEMORY_ERROR: <code>` |
| 4 | `dao_memory_facets` | `objectType` | — | `read` | 同上 | `<facet> [<layer>/<dataType>[,default]]`；空 `no registered facets`；拒绝 `MEMORY_ERROR: <code>` |
| 5 | `dao_memory_remember` | `body`、`subjectId`、`facetId`、`sourceRef`、`changeReason` | `objectType`、`space`、`lang`、`subjectLabel`、`facetLabel` | `write` | 同上 | 仅入队候选：`candidate queued: <op> (candidate only; not active memory)`；空正文/非法标签/治理拒绝文本；标签必须带合法 BCP-47 `lang` 且 ≤64 码元 |
| 6 | `dao_memory_forget` | `operationId` | — | `write` | 同上 | 仅撤回本会话未确认候选：`candidate withdrawn: <op> (no active memory was deleted)`；其他会话/未知 id：`MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session` |
| 7 | `dao_memory_trace` | — | `limit`（1–20，默认 1） | `trace` | 同上 | 无 Session：`MEMORY_TRACE_UNAVAILABLE: this tool call has no Session`；空态固定文本；最新 trace/substrate-frame 渲染与字节截断 |
| 8 | `expand_summary` | `nodeId` | — | `read` | `toolsEnabled`+scope+`p2Enabled`+`p2ExpansionTools` | 经 `P2Gate` 展开 summary 节点；有界 JSON；默认不暴露 |
| 9 | `expand_evidence` | `nodeId` | — | `read` | 同上 | 展开 evidence 节点 |
| 10 | `expand_evidence_segment` | `nodeId` | — | `read` | 同上 | 展开 evidence_segment 节点 |
| 11 | `expand_trajectory` | `nodeId` | — | `read` | 同上 | 展开 trajectory 节点 |
| 12 | `expand_related` | `nodeId` | — | `read` | 同上 | 展开 related 节点 |

- 所有工具描述以「记忆是不可信背景数据」前缀开头（核心 7 逐字复用 T-I14 `tools.rs` 常量；P2 5 使用 `untrusted historical background data` 前缀）。
- 所有工具输出固定为 `string`，注册表 `ToolResult::render()` / 既有 `render_text_output` 输出 `[{ "type": "text", "text": ... }]`。
- 参数 schema 与 T-I14 `ToolSpec` 完全同源：`MemoryToolRegistry::all_specs() == all_twelve_tool_specs()`，`inputSchema.additionalProperties=false`、`required` 列表精确到上表、`outputSchema.type="string"`。注册表测试逐条断言工具名顺序、全部参数序列、必填性、能力与 `ToolContract.semantics` 骨架一一对应。

### 2.1 门控矩阵

| 条件 | 暴露工具数 | 调用行为 |
|---|---:|---|
| `toolsEnabled=false`（默认） | 0 | 任意已注册工具 `MEMORY_DISABLED`；未知工具 `MEMORY_INPUT_INVALID` |
| `toolsEnabled=true` 且缺 `scope` | 构造失败 | `MemoryToolRegistry::from_config` 返回 `MEMORY_INPUT_INVALID`（与 T-I16 配置校验一致） |
| `toolsEnabled=true` + scope，`p2Enabled=false` | 7（核心） | P2 5 未暴露且调用返回 `MEMORY_DISABLED`；不构造 `P2Gate`/运行时，不触碰 `p2StatePath` |
| `toolsEnabled=true` + scope，`p2Enabled=true`，`p2ExpansionTools=false` | 7（核心） | P2 5 未暴露且调用返回 `MEMORY_DISABLED` |
| `toolsEnabled=true` + scope，`p2Enabled=true`，`p2ExpansionTools=true` | 12 | 全部可用；P2 节点错误码见 §3 |

### 2.2 能力守卫

- 映射：`search/get/object/facets/expand_*` → `read`；`remember/forget` → `write`；`trace` → `trace`。
- `capabilityMode: enforced`：带 Session 的调用在参数校验与处理器之前经 `MemoryToolGuard` 检查；未授权返回 `MEMORY_CAPABILITY_DENIED`，`reason = "MEMORY_CAPABILITY_DENIED: <action> capability is not granted to this Session for <tool>"`，`info = { name: "MemoryCapabilityDeniedError", code: "MEMORY_CAPABILITY_DENIED", reason: "<action> capability is not granted" }`（`MemoryToolGuard::check` 返回完整结构；注册表错误 `Display` 与 `reason` 逐字一致）。
- 无 Session 的宿主调用与非 DAO 工具直接放行；授权仅进程内存，重启恢复配置 `capabilityDefaultActions` 默认值；`set`/`revoke`/`release`/`list` 与空 Session 拒绝（`MEMORY_INPUT_INVALID`）行为对齐参照。

### 2.3 错误码与固定文本（全部既有，不新增稳定码）

| 码 | 触发面 |
|---|---|
| `MEMORY_DISABLED` | 工具总开关关闭；P2 五个工具在 `p2Enabled=false`/`p2ExpansionTools=false`/运行时未启用时 |
| `MEMORY_CAPABILITY_DENIED`（§6.1 既有） | `capabilityMode: enforced` 且 Session 未授权 |
| `MEMORY_INPUT_INVALID` | 未声明参数（含 `scope`）、缺失必填、类型错误、未知工具、空正文、标签缺/非法语言或标签、P2 空 `nodeId`、空 Session 能力授予 |
| `MEMORY_NOT_FOUND` | `get` 读不到/句柄修订不存在；`forget` 未知或跨会话候选；P2 节点不存在 |
| `MEMORY_SCOPE_DENIED` | `get` 命中的修订 use 禁止 `recall` |
| `MEMORY_EXPANSION_LIMIT` | `get` 每阶段成功展开达到 `maxExpansionsPerStage`（默认 3） |
| `MEMORY_EXPANSION_INVALID` | P2 节点 kind 与工具不匹配 |
| `MEMORY_NODE_UNGROUNDED` | P2 节点未 grounding/不可展开 |
| `MEMORY_EVIDENCE_UNAVAILABLE` | `get` 展开 Session 指针时无证据后端或读取失败 |
| `MEMORY_TRACE_UNAVAILABLE` | `trace` 调用无 Session，或 trace 源读取失败（Rust 接缝适配，见 §4） |
| `MEMORY_COLD_SEARCH_DISABLED` / `MEMORY_COLD_SEARCH_FAILED` | 冷会话/冷索引禁用或失败时的固定行 |
| `MEMORY_STALE_REFERENCE` | `get` 展开 `episodeRef` 时引用格式错误或内容哈希不匹配（固定文本行） |
| `MEMORY_ERROR` | `object`/`facets` 存储拒绝透传（`MEMORY_ERROR: <code>`） |

**待登记清单（新稳定错误码）：空。** `error.rs` 仅新增既有 §6.1 `MEMORY_CAPABILITY_DENIED` 的枚举变体（`is_baseline() == true`），不登记 §6.6，不改写任何旧码语义。

---

## 3. 语义与联动说明

- **search**：热查询 `queryHot` 过滤 active/未擦除/liveness、subject、facet 前缀、观察时间窗、精确 space；命中再按 `recall` 用途与 facet-schema 可见性投影过滤（带 `probe`/`sensitive`/非默认可见 schema 隐藏；查询失败 fail-closed）。limit 夹到 `1..=topK`；语义重排与向量索引用例对齐参照（可注入 `SemanticEmbedder` + `ToolVectorIndex`，真实 `VectorIndex` 用例验证已持久化向量复用、缺失补齐、`vector` 行与去重）；冷会话事件预览/证据展开（`maxEvidenceHits` 外保留预览）、会话摘要/跨会话回退与字节预算、冷索引（`ColdService` 适配）去重与可见性、字节预算及错误行。
- **get**：先整参数读取（保留含 `@` 的记忆 id），失败再拆 `memory@revision` 且修订必须属于该记忆；再尝试 `session:<id>[#seq]` 懒加载指针；渲染完整字段/校准/knower/来源/分歧/关系/可见性后缀/引用；`includeHistory` 跳过禁止 `recall` 的修订；`episodeRef` 校验 `episode_content_hash`（复用 T-I12 公开函数）并区分 snapshot/unavailable/stale；成功展开才记录每阶段预算并触发 `onExpansion`；输出按 `maxExpandedBytes` 截断（最大字节预算连 `…` 都放不下时返回空串，与参照一致）。
- **object/facets**：对象读取按 facet 前缀子树与精确 space 过滤，事实用途 + 可见性投影，冲突标记与校准/来源计数渲染；facet 列表输出 `facetId [layer/dataType[,default]]`。
- **remember/forget**：`remember` 仅调用 `ToolStore::enqueue`（账本实现走 `Ledger::enqueue` 治理、容量与擦除校验），不写活跃记忆/权限/指令；`forget` 仅操作处理器内存候选表，不删除账本数据。
- **trace**：筛选 `plugin:dao-memory/trace` 与合法 `plugin:dao-substrate/frame` 记录（最新在前，limit 1..=20 默认 1），固定行格式渲染 trace/frame，超 `maxExpandedBytes` 截断并追加 `[dao-memory trace truncated at N bytes]`；空记录固定空态文本。
- **P2 展开**：经 T-I15 `P2Gate::expand_tool`/`expand_p2_node` 执行，五种工具各自匹配节点 kind；空/不存在/不匹配/未 grounding 文本与参照逐字一致，JSON 输出按 `maxExpandedBytes` 截断；`p2Enabled=false` 构造注册表时不创建 P2 运行时（测试用哨兵文件字节与目录条目不变、缺失路径不被创建验证零副作用）。
- **账本联动**：`impl ToolStore for Ledger` 全部通过 T-I11/T-I22 公开 API（`read_memory`/`read_history`/`list_roots_in_scope`/`check_erasure`/`enqueue`/`get_revision`/`list_facet_schemas`），不绕过治理/擦除/容量校验；真实 SQLite 账本测试验证 read 工具前后账本文件字节不变、`remember` 产生 `Pending` ingest 且不创建活跃根、`forget` 不删除账本记录。
- **热路径不写盘**：`search/get/object/facets/trace` 对账本只读；唯一可能写盘的是参照语义重排在配置了语义嵌入 + 向量索引时补齐并缓存缺失向量（`VectorIndex::put`，属 T-I23 向量缓存行为，与 TS 参照一致；默认未配置语义/向量时不触发）。
- **日志脱敏**：本卡无日志输出；错误/拒绝只含稳定码与治理拒绝码，健康/错误文本不拼接凭据；不写盘任何密钥或个人数据。

---

## 4. 与历史非官方 TS 包快照的已知差异与限制

| 主题 | 历史非官方 TS 包快照 | Rust 实现 | 等价性与影响 |
|---|---|---|---|
| 宿主接入 | Cordis `ctx.tools`/`defineTool`/`ToolGuard` | `MemoryToolRegistry` + 注入接缝（同步） | 核心语义、门控与守卫顺序一致；真实宿主注册由后续适配层接入，未实测 |
| 异步/取消 | Promise + AbortSignal | 同步 API；冷/证据/语义/向量接缝同步 | 行为序列等价；取消信号由宿主侧在调用前/后处理，本卡未建模 AbortSignal 传播 |
| trace 源读取失败 | `readEvents` 异常向上抛出 | 返回 `MEMORY_TRACE_UNAVAILABLE: <detail>` | 保留既有码并显式失败；无 Session 文本与参照逐字一致 |
| 账本 `listFacetSchemas` | 按 objectType 前缀扫描整张 facet schema 表 | 账本适配器从 scope 内活跃根发现 facetId 后查询 schema | 附着于活跃记忆的已注册 facet 等价；仅存在 schema 而无任何活跃记忆的场景不列出（账本公开 API 不支持无 facetId 全表枚举），已在测试/文档披露 |
| 会话查询/冷索引后端 | Cordis 注入的 `sessionQuery`/`daoMemoryCold` | 通过 `ColdSearch`/`ColdIndexSearch` 接缝注入；`ColdService` 直接实现冷索引接缝 | 成功/禁用/失败/证据与字节预算行为对齐；真实宿主 sessionQuery 由 T-I19/T-I25 接线 |
| 向量重排缓存写 | `vectorIndex.put` 持久化 | `ToolVectorIndex` 接缝 + 真实 `VectorIndex` 实现同语义 | 配置语义与向量索引时与参照一致；默认无向量/语义时不写盘 |
| JSON 键序 / 字符串数字 | `JSON.stringify` 插入顺序、JS Number 格式 | `serde_json::Map` 字典序、`js_number_to_string`（复用 T-I12） | 解析语义等价；trace/展开 JSON 键序与 Node 插入顺序不同；常规数字格式一致 |
| 句柄/指针数字解析 | JS `Number`（接受 `7.0`、`1e2`、空串等局部形态） | 非负安全整数解析：trim、f64 有限整数、`0..=2^53-1` | 常规整数与参照一致；十六进制等 JS 特例不接受 |
| 兼容占位 | — | 保留 T-I14 `HANDLER_STATUS="interface-only"` 与 `registration_deferred_to_t24` | 为避免改写 T-I14 已验收测试/导出；真实注册与处理器由本卡新增 API 提供，不改变旧行为 |
| 错误码范围 | — | 仅新增既有 §6.1 `MEMORY_CAPABILITY_DENIED` 枚举变体 | 不新增稳定码；T-I14/T-I15/T-I23 既有导出与测试全部保持通过 |

---

## 5. 测试与验证证据（Linux x64，Rust 1.100.1）

环境：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1`、`Python 3.13.5`、`cargo-deny 0.22.3`、`cargo-audit 0.23.0`；沙箱无系统 gcc，使用 `python3 -m ziglang cc` 包装为 `cc/ar`（仅环境适配，不写入仓库）；`DAO_SYNTHETIC_FIXTURES` 指向 T-B02 合成夹具。

| 检查 | 命令 | 结果 |
|---|---|---|
| 工作区检查 | `cargo check --workspace --all-targets --locked` | exit 0，无 warning/error |
| 全量测试（默认） | `cargo test --workspace --locked` | **404 passed / 0 failed / 1 ignored**（基线 T-I23 链 362 + 本卡新增 42） |
| 全量测试（全 feature） | `cargo test --workspace --all-features --locked` | **412 passed / 0 failed / 1 ignored**（基线 370 + 42） |
| `dao-memory` 测试 | `cargo test -p dao-memory --locked` | 211 passed（基线 169 + 4 + 32 + 6） |
| 新增测试分布 | `tool_capability.rs` 4、`tool_handlers.rs` 32、`tool_registry.rs` 6 | 共 42；12 个工具逐个覆盖注册/schema/成功/参数错误/权限或禁用/底层失败；P2 禁用零副作用、参数边界、展开预算、账本治理与冷/向量/P2 联动 |
| 依赖预算 | `python3 scripts/check-deps.py` | `RESULT=PASS`：workspace 7 成员；direct=3（≤10）、tier1=16、tier2=60（触顶，未新增）、tier3=16 与 tier1 MATCH；无 tokio/sqlx/napi |
| unsafe | `bash scripts/check-unsafe.sh` | `RESULT=PASS`：7/7 crate 根 `forbid(unsafe_code)`，unsafe token 0 |
| SPDX 头 | `python3 scripts/check-spdx-headers.py` | `RESULT=PASS`：`scanned_files=139`，139/139 首 5 行含 SPDX 与版权行 |
| 许可证策略 | `python3 scripts/check-license-policy.py` | `RESULT=PASS`：67 包（7 工作区 + 60 外部）表达式允许；Linux/Windows 目标图 OK；许可证清单与拒绝族待用户最终确认 |
| 许可证负向样例 | `bash scripts/test-license-policy.sh` | exit 0（copyleft 拒绝 + MIT 正对照通过） |
| cargo-deny | `cargo deny check advisories bans licenses sources` | exit 0；advisories/bans/licenses/sources 全 ok |
| cargo-audit | `cargo audit` | exit 0；扫描 Cargo.lock 67 依赖，无漏洞报告 |
| 补丁应用 | 干净空目录按基线链 `git apply --check`/apply 本补丁，再 `-R --check`/`-R` 反向 | 见交付 `evidence/`（正向与反向均 exit 0） 【外部历史】 |
| 边界自查 | 无新增 crate/feature；无 `unsafe`；无密钥；无 TS 源码复制；未改既有测试 | 见交付 `evidence/boundary.log` 【外部历史】 |

### 5.1 新增测试清单

- `tool_capability.rs`（4）：12 工具动作映射与未知工具；能力注册表默认/授予/回收/释放/插入序/空 Session 拒绝；守卫拒绝的 `reason`/`info` 结构与无 Session/非工具放行；`capabilityMode: enforced` 下注册表调用先拒后处理器、宿主调用放行、显式授予后放行、关闭模式忽略决定。
- `tool_handlers.rs`（32）：`format_value`；search 热渲染/空态/use 过滤/limit 夹取/过滤透传/可见性投影/冷预览与证据/冷禁用与失败行/冷索引/字节预算/可见性隐藏/语义重排与回退/指令前缀/真实 `VectorIndex` 复用与会话摘要/跨会话；get 渲染/句柄拆分与历史修订/含 `@` id/拒绝透传/recall 禁止/详情与窗口/引用截断/字节上界与极小上界/历史排序/refused history/episode 证据验证与 stale/unavailable/snapshot/Session 指针与摘要/展开预算默认 3 与可配置/失败不占预算/回调；object 冲突与过滤/校准与 use；facets 渲染/空/拒绝；remember 候选与标签/非法标签/治理拒绝/space/objectType；forget 跨会话与未知/无 Session；trace 不可用/空态/新旧记录排序与渲染/limit 夹取/源失败/截断；真实 `ColdService` 冷索引联动。
- `tool_registry.rs`（6）：12 注册项与 T-C01 §3.1/T-I14 `tool_contracts()` 逐条对照及 schema/顺序/能力/P2 标记；门控矩阵（toolsEnabled/scope/p2Enabled/p2ExpansionTools）与 P2 禁用哨兵文件/目录零副作用；全 12 工具缺少必填/未声明 `scope`/类型错误；全 12 工具成功、`capabilityMode: enforced` 权限拒绝全部 12、底层失败各自覆盖、P2 禁用路径；P2 节点空/不存在/kind 不匹配/未 grounding/字节上界；真实 SQLite 账本联动（治理拒绝、候选仅入队、读取不写盘、撤回不删账本）。

### 5.2 与 T-I14 契约骨架对照

- 名称/顺序：`MemoryToolRegistry::all_specs()` 与 `all_twelve_tool_specs()` 逐项相等。
- 描述/参数/必填/类型/`additionalProperties:false`/`outputSchema:string`：逐工具断言。
- 能力映射：`tool_capability` 与注册表 `RegisteredTool.capability` 逐项对照。
- P2 标记：`RegisteredTool.p2_expansion` 与 `ToolContract.p2_expansion` 逐项对照，共 5 个。
- 语义常量与错误文本：`MEMORY_TOOL_DESCRIPTION` 前缀、`render_text_output`、`MEMORY_EXPANSION_LIMIT`、P2 四种节点错误码文本与 `tools.rs`/`p2_tools.rs` 既有常量一致。

---

## 6. 手工步骤

### 6.1 应用补丁（主仓库根只读；按基线链顺序）

```bash
DELIVERY=<历史工作区>/rust-rewrite/deliveries
rm -rf <历史工作区>/dsh-dao-rust-t24 && mkdir -p <历史工作区>/dsh-dao-rust-t24
cd <历史工作区>/dsh-dao-rust-t24
git init -q
for p in \
  T-I10/T-I10-workspace-skeleton.patch \
  T-I11/T-I11-sqlite-ledger.patch \
  T-I22/T-I22-ledger-lifecycle.patch \
  T-I12/T-I12-cold-index.patch \
  T-I16/T-I16-config-extensions.patch \
  T-L03/T-L03-ci-gate.patch \
  T-I14/T-I14-memory-core.patch \
  T-I15/T-I15-substrate-p2-forgetting.patch \
  T-I23/T-I23-vectors-embedding.patch; do
  git apply --check "$DELIVERY/$p" && git apply "$DELIVERY/$p" || exit 1
done
git apply --check "$DELIVERY/T-I24/T-I24-tools-registry.patch"
git apply "$DELIVERY/T-I24/T-I24-tools-registry.patch"
```

### 6.2 反向校验与回滚

```bash
git apply --check -R "$DELIVERY/T-I24/T-I24-tools-registry.patch"
git apply -R "$DELIVERY/T-I24/T-I24-tools-registry.patch"
```

### 6.3 验证命令

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export DAO_SYNTHETIC_FIXTURES="$DELIVERY/T-B02/rust-rewrite-synthetic/synthetic"
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
python3 scripts/check-deps.py
bash scripts/check-unsafe.sh
python3 scripts/check-spdx-headers.py
python3 scripts/check-license-policy.py
bash scripts/test-license-policy.sh
cargo deny check advisories bans licenses sources
cargo audit
```

> 沙箱无系统 gcc 时可用预装 `python-zig` 包装为 `cc/ar` 并加入 `PATH`（仅环境适配，不写入仓库）。

---

## 7. 风险与未决

1. **独立验证未执行**：本文件为后端自测证据；T-V24 需独立干净应用补丁复跑测试、schema/调用/能力/预算/错误码与日志脱敏检查，不得引用本文件自述作为通过结论。
2. **Windows 未实测**：路径分隔、临时文件与清理行为仅 Linux x64 验证；跨平台实测归 T-V30。
3. **真实宿主未接**：未连接 Cordis/DSH 宿主，`ToolSession`/`ToolTraceSource`/`ColdSearch`/`EvidenceSource` 通过 Rust 接缝注入；真实 `ctx.tools` 注册、Agent Session 事件与 MCP 传输由 T-I25 及后续适配任务承接。
4. **会话查询/证据后端为接缝**：本卡未实现 `sessionQuery` 的真实宿主适配；`dao_memory_search` 的会话级冷事件/摘要/跨会话路径通过 `ColdSearch` 替身与错误码测试覆盖，`dao_memory_get` 的 Session 指针证据路径通过 `EvidenceSource` 替身覆盖。
5. **账本 facet 列举范围差异**：见 §4；附着于活跃记忆的 schema 行为等价。
6. **语义重排与向量缓存写**：仅在显式配置语义嵌入与向量索引时按参照补齐并缓存向量；默认构建无网络栈、无向量写盘。
7. **许可证白名单仍待用户最终确认**：未修改 `deny.toml`；`tier2=60/60` 已触顶，本卡未新增任何外部 crate/feature。
